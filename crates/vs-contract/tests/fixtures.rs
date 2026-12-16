use serde::{Serialize, de::DeserializeOwned};
use vs_contract::{Completed, Failed, Request};

fn roundtrip<T: DeserializeOwned + Serialize>(json: &str) {
    let typed: T = serde_json::from_str(json).unwrap();
    let actual = serde_json::to_value(typed).unwrap();
    let expected: serde_json::Value = serde_json::from_str(json).unwrap();
    fn equal(a: &serde_json::Value, b: &serde_json::Value) -> bool {
        match (a, b) {
            (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
                a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|x| equal(v, x)))
            }
            (serde_json::Value::Array(a), serde_json::Value::Array(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| equal(a, b))
            }
            (serde_json::Value::Number(a), serde_json::Value::Number(b)) => {
                a.as_f64() == b.as_f64()
            }
            _ => a == b,
        }
    }
    assert!(equal(&actual, &expected), "{actual} != {expected}");
}

#[test]
fn fixtures() {
    roundtrip::<Request>(include_str!("../../../contract/request.json"));
    roundtrip::<Completed>(include_str!("../../../contract/result.json"));
    roundtrip::<Failed>(include_str!("../../../contract/error.json"));
}
