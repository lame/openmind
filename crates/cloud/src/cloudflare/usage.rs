//! Daily use from Cloudflare's GraphQL API: invocations and R2 storage.

use std::collections::BTreeMap;
use std::fmt::Write;

use async_trait::async_trait;
use jiff::civil::Date;
use serde_json::{Value, json};

use super::Cloudflare;
use crate::invoice::Meter;
use crate::run::{HostFault, Hosted};
use crate::usage::Meters;

const AT_MOST: usize = 25;
const BYTES_IN_MB: u64 = 1_000_000;

#[async_trait(?Send)]
impl Meters for Cloudflare<'_> {
    async fn day(
        &self,
        instances: &[(String, String)],
        on: Date,
    ) -> Hosted<Vec<(String, Meter, u64)>> {
        let mut found: BTreeMap<(String, Meter), u64> = BTreeMap::new();
        for chunk in instances.chunks(AT_MOST) {
            let requests = self.requests_for(chunk, on).await?;
            let files = self.files_for(chunk, on).await?;
            for (script, meter, amount) in requests.into_iter().chain(files) {
                found.insert((script, meter), amount);
            }
        }
        let mut rows = Vec::new();
        for (script, _) in instances {
            for meter in [Meter::Requests, Meter::FileMb] {
                let amount = found.get(&(script.clone(), meter)).copied().unwrap_or(0);
                rows.push((script.clone(), meter, amount));
            }
        }
        Ok(rows)
    }
}

fn start_of(day: Date) -> String {
    format!("{day}T00:00:00Z")
}

fn end_of(day: Date) -> String {
    format!("{}T00:00:00Z", day.tomorrow().unwrap_or(day))
}

fn last_moment(day: Date) -> String {
    format!("{day}T23:59:59Z")
}

fn build_requests_query(count: usize) -> String {
    let mut fields = String::new();
    let mut declarations = String::new();
    for index in 0..count {
        writeln!(
            fields,
            "i{index}: workersInvocationsAdaptive(limit: 1, filter: {{scriptName: $s{index}, dispatchNamespaceName: $ns, datetime_geq: $from, datetime_lt: $to}}) {{ sum {{ requests }} }}"
        )
        .ok();
        write!(declarations, ", $s{index}: String!").ok();
    }
    format!(
        "query($tag: String!, $ns: String!, $from: Time!, $to: Time!{declarations}) {{\n viewer {{ accounts(filter: {{accountTag: $tag}}) {{\n{fields} }} }}\n}}"
    )
}

fn build_files_query(count: usize) -> String {
    let mut fields = String::new();
    let mut declarations = String::new();
    for index in 0..count {
        writeln!(
            fields,
            "i{index}: r2StorageAdaptiveGroups(limit: 1, filter: {{bucketName: $b{index}, datetime_geq: $from, datetime_leq: $to}}, orderBy: [datetime_DESC]) {{ max {{ payloadSize metadataSize }} }}"
        )
        .ok();
        write!(declarations, ", $b{index}: String!").ok();
    }
    format!(
        "query($tag: String!, $from: Time!, $to: Time!{declarations}) {{\n viewer {{ accounts(filter: {{accountTag: $tag}}) {{\n{fields} }} }}\n}}"
    )
}

fn account_of(data: &Value) -> Hosted<&Value> {
    let accounts = data
        .get("viewer")
        .and_then(|viewer| viewer.get("accounts"))
        .and_then(Value::as_array)
        .ok_or(HostFault::Later)?;
    accounts.first().ok_or(HostFault::Later)
}

fn first_group<'a>(account: &'a Value, alias: &str) -> Hosted<Option<&'a Value>> {
    let groups = account
        .get(alias)
        .ok_or(HostFault::Later)?
        .as_array()
        .ok_or(HostFault::Later)?;
    Ok(groups.first())
}

fn requests_amount(data: &Value, index: usize) -> Hosted<u64> {
    let account = account_of(data)?;
    let alias = format!("i{index}");
    let Some(group) = first_group(account, &alias)? else {
        return Ok(0);
    };
    group
        .get("sum")
        .and_then(|sum| sum.get("requests"))
        .and_then(Value::as_u64)
        .ok_or(HostFault::Later)
}

fn file_amount(data: &Value, index: usize) -> Hosted<u64> {
    let account = account_of(data)?;
    let alias = format!("i{index}");
    let Some(group) = first_group(account, &alias)? else {
        return Ok(0);
    };
    let largest = group.get("max").ok_or(HostFault::Later)?;
    let payload = largest
        .get("payloadSize")
        .and_then(Value::as_u64)
        .ok_or(HostFault::Later)?;
    let metadata = largest
        .get("metadataSize")
        .and_then(Value::as_u64)
        .ok_or(HostFault::Later)?;
    Ok(payload.saturating_add(metadata).div_ceil(BYTES_IN_MB))
}

impl Cloudflare<'_> {
    async fn requests_for(
        &self,
        instances: &[(String, String)],
        on: Date,
    ) -> Hosted<Vec<(String, Meter, u64)>> {
        let query = build_requests_query(instances.len());
        let mut variables = json!({
            "tag": self.account.account_id,
            "ns": self.account.namespace,
            "from": start_of(on),
            "to": end_of(on),
        });
        if let Some(map) = variables.as_object_mut() {
            for (index, (script, _)) in instances.iter().enumerate() {
                map.insert(format!("s{index}"), Value::String(script.clone()));
            }
        }
        let data = self.graphql(&query, variables).await?;
        let mut rows = Vec::new();
        for (index, (script, _)) in instances.iter().enumerate() {
            rows.push((
                script.clone(),
                Meter::Requests,
                requests_amount(&data, index)?,
            ));
        }
        Ok(rows)
    }

    async fn files_for(
        &self,
        instances: &[(String, String)],
        on: Date,
    ) -> Hosted<Vec<(String, Meter, u64)>> {
        let query = build_files_query(instances.len());
        let mut variables = json!({
            "tag": self.account.account_id,
            "from": start_of(on),
            "to": last_moment(on),
        });
        if let Some(map) = variables.as_object_mut() {
            for (index, (_, bucket)) in instances.iter().enumerate() {
                map.insert(format!("b{index}"), Value::String(bucket.clone()));
            }
        }
        let data = self.graphql(&query, variables).await?;
        let mut rows = Vec::new();
        for (index, (script, _)) in instances.iter().enumerate() {
            rows.push((script.clone(), Meter::FileMb, file_amount(&data, index)?));
        }
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn requests_answer(alias: &Value) -> Value {
        json!({ "viewer": { "accounts": [{ "i0": alias }] } })
    }

    fn files_answer(alias: &Value) -> Value {
        json!({ "viewer": { "accounts": [{ "i0": alias }] } })
    }

    #[test]
    fn reads_the_first_group_of_an_array_for_both_datasets() {
        let requests = requests_answer(&json!([{ "sum": { "requests": 12 } }]));
        assert_eq!(requests_amount(&requests, 0), Ok(12));
        assert_eq!(requests_amount(&requests_answer(&json!([])), 0), Ok(0));
        let files = files_answer(&json!([{ "max": { "payloadSize": 1, "metadataSize": 2 } }]));
        assert_eq!(file_amount(&files, 0), Ok(1));
        let bigger = files_answer(&json!([{
            "max": { "payloadSize": 1_500_000, "metadataSize": 500_000 }
        }]));
        assert_eq!(file_amount(&bigger, 0), Ok(2));
        assert_eq!(file_amount(&files_answer(&json!([])), 0), Ok(0));
    }

    #[test]
    fn a_wrong_shape_of_an_answer_is_always_later() {
        let wrong = [
            json!({}),
            json!({ "viewer": {} }),
            json!({ "viewer": { "accounts": [] } }),
            json!({ "viewer": { "accounts": {} } }),
            json!({ "viewer": { "accounts": [{}] } }),
            json!({ "viewer": { "accounts": [{ "i0": {} }] } }),
            json!({ "viewer": { "accounts": [{ "i0": [{}] }] } }),
            json!({ "viewer": { "accounts": [{ "i0": [{ "sum": {} }] }] } }),
            json!({ "viewer": { "accounts": [{ "i0": [{ "sum": { "requests": "12" } }] }] } }),
        ];
        for answer in wrong {
            assert_eq!(
                requests_amount(&answer, 0),
                Err(HostFault::Later),
                "{answer}"
            );
        }
        let wrong_files = [
            json!({}),
            json!({ "viewer": { "accounts": [] } }),
            json!({ "viewer": { "accounts": [{}] } }),
            json!({ "viewer": { "accounts": [{ "i0": [{ "max": { "payloadSize": 1 } }] }] } }),
            json!({ "viewer": { "accounts": [{ "i0": [{ "max": { "metadataSize": 1 } }] }] } }),
            json!({ "viewer": { "accounts": [{ "i0": [{}] }] } }),
            json!({ "viewer": { "accounts": [{ "i0": [{ "max": "x" }] }] } }),
        ];
        for answer in wrong_files {
            assert_eq!(file_amount(&answer, 0), Err(HostFault::Later), "{answer}");
        }
    }
}
