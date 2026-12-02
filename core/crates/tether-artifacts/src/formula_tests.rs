use super::*;

#[test]
fn formulas_support_aggregates_arithmetic_and_cycles() {
    let sheet = Sheet {
        name: "Totals".into(),
        rows: vec![vec!["2".into(), "4".into()], vec!["6".into(), "8".into()]],
        formulas: vec![
            Formula {
                cell: "C1".into(),
                expression: "=SUM(A1:B2)".into(),
            },
            Formula {
                cell: "C2".into(),
                expression: "=AVERAGE(A1:B2)+MIN(A1:B2)*MAX(A1:B2)".into(),
            },
        ],
        cell_formats: vec![],
    };
    let result = evaluate_sheet(&sheet).unwrap();
    assert_eq!(result[0][2], "20");
    assert_eq!(result[1][2], "21");

    let cycle = Sheet {
        formulas: vec![
            Formula {
                cell: "A1".into(),
                expression: "=B1".into(),
            },
            Formula {
                cell: "B1".into(),
                expression: "=A1".into(),
            },
        ],
        ..sheet
    };
    assert!(
        matches!(evaluate_sheet(&cycle), Err(ArtifactError::Invalid(message)) if message.contains("cycle"))
    );
}
