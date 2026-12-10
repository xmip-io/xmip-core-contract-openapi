#![forbid(unsafe_code)]
// A Party's Stream is read here, so no count or index taken from it wraps or
// panics; the tests' own made-up input is left to them.
#![cfg_attr(
    not(test),
    warn(clippy::arithmetic_side_effects, clippy::indexing_slicing)
)]

//! The `OpenAPI` content contract — a technology of `xmip-core-contract`.
//!
//! Two claims, decided 2026-09-07 (ADR-0042): **well-formedness is a given**
//! and **conformance is a given once a contract is named**.
//!
//! Well-formed here is a *sound description*: a JSON object that says which
//! `OpenAPI` it is (`openapi` 3.x, or `swagger` 2.0), names its `info.title`
//! and `info.version`, keeps its `paths` as an object of templates that
//! begin with `/`, gives every operation under them its `responses` where
//! the version requires it, and refers with `$ref` only to what the
//! document itself holds. A description that points at a component it does
//! not have is the one every generated client breaks on.
//!
//! Conformance is the *operation*: a Location that names this contract with
//! `POST /orders` bound has every description held to defining that method
//! on that path, and `placeOrder` to an operation of that id. A description
//! in YAML is the same document in another notation and is the next layer
//! here; the schemas inside are `xmip-core-contract-json-schema`'s.
//!
//! **Built with its `declaration` feature alone** the crate is
//! [`declaration`].

#[cfg(feature = "declaration")]
pub mod declaration;

#[cfg(feature = "default")]
pub mod description;

#[cfg(feature = "default")]
use std::fmt;

#[cfg(feature = "default")]
use contract::place::Place;
#[cfg(feature = "default")]
use contract::reference;
#[cfg(feature = "default")]
use xcore::settings::Settings;

#[cfg(feature = "default")]
use contract::{
    Contract, ContractDescriptor, ContractError, ContractFactory, ContractId, ValidationIssue,
    ValidationResult,
};
#[cfg(feature = "default")]
use description::METHODS;
#[cfg(feature = "default")]
use serde_json::Value;
#[cfg(feature = "default")]
use stream::Stream;

/// The bound operation: a method and path, or an operation id.
#[cfg(feature = "default")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operation {
    Route { method: String, path: String },
    Id(String),
}

#[cfg(feature = "default")]
impl Operation {
    /// `POST /orders` or `placeOrder`.
    ///
    /// # Errors
    /// An empty reference, or a method with no path.
    pub fn parse(reference: &str) -> Result<Self, ContractError> {
        let reference = reference.trim();
        if reference.is_empty() {
            return Err(ContractError::new("an empty operation reference"));
        }
        match reference.split_once(' ') {
            Some((method, path)) if path.trim().starts_with('/') => Ok(Self::Route {
                method: method.to_ascii_lowercase(),
                path: path.trim().to_string(),
            }),
            Some(_) => Err(ContractError::new(format!(
                "{reference:?} is not METHOD /path or an operationId"
            ))),
            None => Ok(Self::Id(reference.to_string())),
        }
    }
}

/// The operation as a Location names it: `POST /orders` or `placeOrder`.
#[cfg(feature = "default")]
impl fmt::Display for Operation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Route { method, path } => write!(f, "{} {path}", method.to_ascii_uppercase()),
            Self::Id(id) => f.write_str(id),
        }
    }
}

/// The `OpenAPI` contract, bare or bound to an operation.
#[cfg(feature = "default")]
#[derive(Debug)]
pub struct OpenApi {
    descriptor: ContractDescriptor,
    operation: Option<Operation>,
}

#[cfg(feature = "default")]
impl OpenApi {
    /// A sound description, of any operations.
    #[must_use]
    pub fn new() -> Self {
        Self {
            descriptor: descriptor("openapi".to_string()),
            operation: None,
        }
    }

    /// A sound description that defines `operation`.
    #[must_use]
    pub fn of(operation: Operation) -> Self {
        Self {
            descriptor: descriptor(format!("openapi:{operation}")),
            operation: Some(operation),
        }
    }

    /// Whether an operation is bound.
    #[must_use]
    pub fn is_bound(&self) -> bool {
        self.operation.is_some()
    }
}

#[cfg(feature = "default")]
impl Default for OpenApi {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "default")]
fn descriptor(id: String) -> ContractDescriptor {
    ContractDescriptor {
        id: ContractId(id),
        version: "1".to_string(),
        representation: "application/vnd.oai.openapi+json".to_string(),
    }
}

/// Every departure of `document` from a sound description.
#[cfg(feature = "default")]
fn soundness(document: &Value) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let Some(object) = document.as_object() else {
        return vec![ValidationIssue::malformed(
            "the document is not a JSON object",
        )];
    };
    let version = object
        .get("openapi")
        .or_else(|| object.get("swagger"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let responses_required = !version.starts_with("3.1");
    if !(version.starts_with("3.") || version == "2.0") {
        issues.push(ValidationIssue::new(
            "structure",
            "neither openapi 3.x nor swagger 2.0 is declared",
            Some("/openapi".into()),
        ));
    }
    for field in ["title", "version"] {
        if object
            .get("info")
            .and_then(|info| info.get(field))
            .and_then(Value::as_str)
            .is_none()
        {
            issues.push(ValidationIssue::new(
                "structure",
                format!("info.{field} is missing"),
                Some("/info".into()),
            ));
        }
    }
    match object.get("paths") {
        Some(Value::Object(paths)) => {
            for (template, item) in paths {
                if !template.starts_with('/') {
                    issues.push(ValidationIssue::new(
                        "structure",
                        "a path template that does not begin with /",
                        Some(Place::Root.field("paths").field(template).pointer()),
                    ));
                }
                let Some(item) = item.as_object() else {
                    continue;
                };
                for method in METHODS {
                    if let Some(operation) = item.get(method)
                        && responses_required
                        && operation
                            .get("responses")
                            .and_then(Value::as_object)
                            .is_none()
                    {
                        issues.push(ValidationIssue::new(
                            "structure",
                            "an operation without responses",
                            Some(
                                Place::Root
                                    .field("paths")
                                    .field(template)
                                    .field(method)
                                    .pointer(),
                            ),
                        ));
                    }
                }
            }
        }
        Some(_) => issues.push(ValidationIssue::new(
            "structure",
            "paths is not an object",
            Some("/paths".into()),
        )),
        None if responses_required => {
            issues.push(ValidationIssue::new(
                "structure",
                "paths is missing",
                Some("/paths".into()),
            ));
        }
        None => {}
    }
    issues.extend(reference::dangling(document));
    issues
}

/// Whether `document` defines `operation`, asked of what it declares without
/// keeping any of it.
#[cfg(feature = "default")]
fn defines(document: &Value, operation: &Operation) -> bool {
    description::declarations(document).any(|(declared_method, template, operation_id)| {
        match operation {
            Operation::Route { method, path } => declared_method == method && template == path,
            Operation::Id(id) => operation_id == Some(id.as_str()),
        }
    })
}

#[cfg(feature = "default")]
impl Contract for OpenApi {
    fn descriptor(&self) -> &ContractDescriptor {
        &self.descriptor
    }

    fn identify(&self, stream: &Stream) -> Result<bool, ContractError> {
        if stream
            .media_type()
            .map(contract::media::essence)
            .is_some_and(|essence| {
                essence.eq_ignore_ascii_case("application/vnd.oai.openapi+json")
                    || essence.eq_ignore_ascii_case("application/vnd.oai.openapi")
            })
        {
            return Ok(true);
        }
        let Ok(text) = contract::text(stream)? else {
            return Ok(false);
        };
        Ok(text.contains("\"openapi\"") || text.contains("\"swagger\""))
    }

    fn validate(&self, stream: &Stream) -> Result<ValidationResult, ContractError> {
        let document: Value = match serde_json::from_slice(stream.load()?) {
            Ok(document) => document,
            Err(error) => {
                return Ok(ValidationResult::of(vec![ValidationIssue::malformed(
                    format!("not JSON: {error}"),
                )]));
            }
        };
        let mut issues = soundness(&document);
        if let Some(operation) = &self.operation
            && !defines(&document, operation)
        {
            issues.push(ValidationIssue::new(
                "operation",
                format!("does not define {operation}"),
                Some("/paths".into()),
            ));
        }
        Ok(ValidationResult::of(issues))
    }
}

/// Loads the contract a Location names: an empty reference is the bare
/// contract, anything else an operation, `POST /orders` or `placeOrder`.
#[cfg(feature = "default")]
#[derive(Debug)]
pub struct OpenApiFactory;

#[cfg(feature = "default")]
impl ContractFactory for OpenApiFactory {
    fn technology(&self) -> &'static str {
        declaration::NAME
    }

    fn settings(&self) -> &'static Settings {
        declaration::SETTINGS
    }

    fn load(&self, reference: &str) -> Result<Box<dyn Contract>, ContractError> {
        if reference.trim().is_empty() {
            return Ok(Box::new(OpenApi::new()));
        }
        Ok(Box::new(OpenApi::of(Operation::parse(reference)?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::fixture::stream_as as stream;

    const ORDERS: &str = r##"{
        "openapi": "3.0.3",
        "info": {"title": "Orders", "version": "1"},
        "paths": {
            "/orders": {
                "post": {
                    "operationId": "placeOrder",
                    "requestBody": {"content": {"application/json": {"schema":
                        {"$ref": "#/components/schemas/Order"}}}},
                    "responses": {"201": {"description": "placed"}}
                },
                "get": {"responses": {"200": {"$ref": "#/components/responses/List"}}}
            }
        },
        "components": {
            "schemas": {"Order": {"type": "object"}},
            "responses": {"List": {"description": "the orders"}}
        }
    }"##;

    #[test]
    fn a_sound_description_holds_bare_and_bound() {
        let bare = OpenApi::new();
        assert!(
            bare.identify(&stream(ORDERS, None))
                .expect("the Stream should be looked at")
        );
        assert!(
            bare.identify(&stream("{}", Some("application/vnd.oai.openapi+json")))
                .expect("the Stream should be looked at")
        );
        assert!(
            !bare
                .identify(&stream("{\"a\":1}", None))
                .expect("the Stream should be looked at")
        );
        let result = bare
            .validate(&stream(ORDERS, None))
            .expect("the Stream should be judged");
        assert!(result.valid, "{:?}", result.issues);
        for reference in ["POST /orders", "get /orders", "placeOrder"] {
            let bound = OpenApiFactory
                .load(reference)
                .expect("the reference should load");
            assert!(
                bound
                    .validate(&stream(ORDERS, None))
                    .expect("the Stream should be judged")
                    .valid,
                "{reference}"
            );
        }
        assert_eq!(
            OpenApiFactory
                .load("post /orders")
                .expect("the reference should load")
                .descriptor()
                .id
                .0,
            "openapi:POST /orders"
        );
        assert!(
            OpenApi::of(Operation::parse("x").expect("an operation reference should parse"))
                .is_bound()
        );
        let swagger = r#"{"swagger":"2.0","info":{"title":"t","version":"1"},"paths":{}}"#;
        assert!(
            bare.validate(&stream(swagger, None))
                .expect("the Stream should be judged")
                .valid
        );
        let webhooks = r#"{"openapi":"3.1.0","info":{"title":"t","version":"1"},"webhooks":{}}"#;
        assert!(
            bare.validate(&stream(webhooks, None))
                .expect("the Stream should be judged")
                .valid
        );
    }

    #[test]
    fn departures_are_named_with_their_paths() {
        let broken = ORDERS
            .replace("#/components/schemas/Order", "#/components/schemas/Nope")
            .replace("\"/orders\"", "\"orders\"")
            .replace("\"version\": \"1\"", "\"v\": \"1\"");
        let result = OpenApi::new()
            .validate(&stream(&broken, None))
            .expect("the Stream should be judged");
        let messages: Vec<&str> = result.issues.iter().map(|i| i.message.as_str()).collect();
        assert_eq!(result.issues.len(), 3, "{messages:?}");
        assert_eq!(messages[0], "info.version is missing");
        assert_eq!(messages[1], "a path template that does not begin with /");
        assert!(messages[2].contains("$ref #/components/schemas/Nope does not land"));
        assert_eq!(
            result.issues[2].path.as_deref(),
            Some("/paths/orders/post/requestBody/content/application~1json/schema")
        );
        let no_responses = ORDERS.replace(
            r#""responses": {"201": {"description": "placed"}}"#,
            "\"x\": 1",
        );
        let result = OpenApi::new()
            .validate(&stream(&no_responses, None))
            .expect("the Stream should be judged");
        assert_eq!(result.issues[0].message, "an operation without responses");
        let bound = OpenApi::of(
            Operation::parse("DELETE /orders").expect("an operation reference should parse"),
        );
        let result = bound
            .validate(&stream(ORDERS, None))
            .expect("the Stream should be judged");
        assert_eq!(result.issues[0].code, "operation");
        assert_eq!(result.issues[0].message, "does not define DELETE /orders");
        let bound = OpenApi::of(
            Operation::parse("cancelOrder").expect("an operation reference should parse"),
        );
        assert!(
            !bound
                .validate(&stream(ORDERS, None))
                .expect("the Stream should be judged")
                .valid
        );
    }

    #[test]
    fn what_is_not_a_description_does_not_hold() {
        let result = OpenApi::new()
            .validate(&stream("[1]", None))
            .expect("the Stream should be judged");
        assert_eq!(result.issues[0].code, "malformed");
        let result = OpenApi::new()
            .validate(&stream("{nope", None))
            .expect("the Stream should be judged");
        assert_eq!(result.issues[0].code, "malformed");
        let result = OpenApi::new()
            .validate(&stream(
                r#"{"info":{"title":"t","version":"1"},"paths":[]}"#,
                None,
            ))
            .expect("the Stream should be judged");
        assert_eq!(result.issues.len(), 2);
        assert!(Operation::parse("").is_err());
        assert!(Operation::parse("POST orders").is_err());
    }

    #[test]
    fn openapi_declares_its_settings_and_reads_through_them() {
        use declaration::SETTINGS;
        use xcore::settings::{Applies, given};
        SETTINGS.assert_sound();
        assert!(OpenApiFactory.open(Applies::Both, &[]).is_ok(), "bare");
        let bound = OpenApiFactory
            .open(Applies::Receive, &[given("reference", "POST /orders")])
            .expect("the reference should open the bound contract");
        assert!(bound.descriptor().id.0.contains("/orders"));
        let refused = OpenApiFactory
            .open(Applies::Send, &[given("unheard_of", "x")])
            .err()
            .expect("an unknown setting should be refused");
        assert!(
            refused.message.contains("unheard_of"),
            "{}",
            refused.message
        );
    }
}
