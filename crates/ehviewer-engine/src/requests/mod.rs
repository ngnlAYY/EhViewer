//! The gallery planners' output as transport requests.

use ehviewer_http::ApiRequest;
use ehviewer_net::exchange::{Field, FieldValue, Method, Plan};
use ehviewer_net::gallery::FormField;
use ehviewer_net::gallery::request::GalleryRequestPlan;
use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::Value;

/// A `GET` that follows redirects.
pub(crate) fn get(url: &str, referer: Option<&str>) -> Plan {
    Plan {
        method: Method::Get,
        url: url.to_owned(),
        referer: referer.map(str::to_owned),
        origin: None,
        form: Vec::new(),
        follow_redirects: true,
        attempts: 1,
        accept: None,
    }
}

/// A form `POST` that follows redirects (a `POST` redirect is returned, not
/// followed).
pub(crate) fn form_post(
    url: &str,
    referer: Option<&str>,
    origin: Option<&str>,
    form: Vec<FormField>,
) -> Plan {
    Plan {
        method: Method::Post,
        origin: origin.map(str::to_owned),
        form: form
            .into_iter()
            .map(|field| Field {
                name: field.name,
                value: FieldValue::Text(field.value),
            })
            .collect(),
        ..get(url, referer)
    }
}

/// The JSON request of a gallery API `plan`.
///
/// # Panics
/// When the plan has no body, or a body that is not a JSON object; the
/// planner writes one for every API request.
pub(crate) fn api(plan: GalleryRequestPlan) -> ApiRequest {
    let body = plan.body.expect("an API plan carries a JSON body");
    let Members(members) = serde_json::from_str(&body).expect("the planner writes a JSON object");
    ApiRequest {
        url: plan.url,
        referer: plan.referer,
        origin: Some(plan.origin),
        members,
        signed: plan.credentials,
    }
}

/// The members of a JSON object in document order.
struct Members(Vec<(String, Value)>);

impl<'de> Deserialize<'de> for Members {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Ordered;

        impl<'de> Visitor<'de> for Ordered {
            type Value = Members;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a JSON object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Members, A::Error> {
                let mut members = Vec::new();
                while let Some(member) = map.next_entry::<String, Value>()? {
                    members.push(member);
                }
                Ok(Members(members))
            }
        }

        deserializer.deserialize_map(Ordered)
    }
}

#[cfg(test)]
mod tests;
