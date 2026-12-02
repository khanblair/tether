use super::*;
use crate::payload::{ArtifactPayload, DataPayload, TableSpec, default_data_view};

#[test]
fn data_query_filters_typed_rows_and_rejects_unknown_columns() {
    let data = DataPayload {
        columns: vec!["name".into(), "cost".into()],
        rows: vec![
            vec!["alpha".into(), 12.into()],
            vec!["beta".into(), 4.into()],
        ],
        chart: None,
        query: String::new(),
        view: default_data_view(),
        table: TableSpec::default(),
    };
    let result = filter_data(&data, "cost >= 10", 1).unwrap();
    assert_eq!(
        result.rows,
        vec![vec![serde_json::json!("alpha"), serde_json::json!(12)]]
    );
    assert!(filter_data(&data, "missing = 1", 10).is_err());
}

#[test]
fn data_table_settings_survive_serialization_and_filtering() {
    let data = DataPayload {
        columns: vec!["name".into(), "cost".into()],
        rows: vec![vec!["alpha".into(), 12.into()]],
        chart: None,
        query: String::new(),
        view: "table".into(),
        table: TableSpec {
            visible_columns: vec!["name".into()],
            sort_column: Some("cost".into()),
            descending: true,
        },
    };
    let saved: DataPayload = serde_json::from_slice(&serde_json::to_vec(&data).unwrap()).unwrap();
    assert_eq!(saved, data);
    assert_eq!(
        filter_data(&saved, "cost >= 10", 10).unwrap().table,
        data.table
    );
    let invalid = DataPayload {
        table: TableSpec {
            sort_column: Some("unknown".into()),
            ..data.table.clone()
        },
        ..data
    };
    assert!(ArtifactPayload::Data(invalid).validate().is_err());
}
