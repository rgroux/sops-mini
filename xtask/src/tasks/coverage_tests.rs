use super::*;

#[test]
fn summary_rows() {
    let summary = "\
Filename                      Regions    Missed Regions     Cover   Functions  Missed Functions  Executed       Lines      Missed Lines     Cover    Branches   Missed Branches     Cover
---------------------------------------------------------------------------------------------------------------------------------------------------------
server/web_static.rs              285                22    92.28%          22                 1    95.45%         180                14    92.22%           0                 0         -
---------------------------------------------------------------------------------------------------------------------------------------------------------
TOTAL                           42736              5871    86.26%        2853               404    85.84%       25543              3013    88.20%           0                 0         -
";
    let rows = parse(summary);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].name, "server/web_static.rs");
    assert_eq!((rows[0].lines, rows[0].lines_missed), (180, 14));
    assert!((rows[1].lines_percent() - 88.2).abs() < 0.01);
    assert!((rows[1].functions_percent() - 85.84).abs() < 0.01);
    assert!((percent(0, 0) - 100.0).abs() < f64::EPSILON);
}
