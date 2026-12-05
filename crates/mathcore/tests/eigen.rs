//! Step 9f: `eigen(A)` (docs/design/vectors-matrices.md): eigenvalues by `solve`, eigenvectors
//! by fraction-free elimination.

use mathcore::{Definitions, eigen_call, parse_with};

fn eigen(text: &str) -> String {
    match eigen_call(text, &Definitions::default()) {
        Ok(Some(found)) => found.to_string(),
        Ok(None) => panic!("{text} isn't an eigen call"),
        Err(e) => panic!("{text}: {e}"),
    }
}

fn refused(text: &str) -> String {
    match eigen_call(text, &Definitions::default()) {
        Err(e) => e.message,
        other => panic!("{text} should be refused, gave {other:?}"),
    }
}

#[test]
fn a_symmetric_matrix_has_two_real_eigenvalues_and_their_vectors() {
    assert_eq!(eigen("eigen([[2, 1], [1, 2]])"), "λ = 1: vector(1, -1); λ = 3: vector(1, 1)");
    assert_eq!(eigen("eigen([[2, 0], [0, 3]])"), "λ = 2: vector(1, 0); λ = 3: vector(0, 1)");
}

#[test]
fn a_triangular_matrix_and_a_repeated_eigenvalue() {
    assert_eq!(eigen("eigen([[1, 1], [0, 1]])"), "λ = 1: vector(1, 0)");
    // two independent eigenvectors: every direction
    assert_eq!(eigen("eigen([[2, 0], [0, 2]])"), "λ = 2: vector(1, 0), vector(0, 1)");
}

#[test]
fn irrational_eigenvalues_are_exact() {
    let text = eigen("eigen([[1, 1], [1, 0]])");
    assert!(text.contains("sqrt(5)"), "{text}");
    assert_eq!(text.matches("λ =").count(), 2, "{text}");
    assert_eq!(text.matches("vector(").count(), 2, "{text}");
}

#[test]
fn complex_eigenvalues_are_listed_with_no_vectors() {
    let text = eigen("eigen([[0, -1], [1, 0]])");
    assert_eq!(text, "no real eigenvalues; in ℂ: λ = -i or λ = i");
}

#[test]
fn a_three_by_three_with_three_real_eigenvalues() {
    let text = eigen("eigen([[2, 0, 0], [0, 3, 4], [0, 4, 9]])");
    assert_eq!(text, "λ = 1: vector(0, 2, -1); λ = 2: vector(1, 0, 0); λ = 11: vector(0, 1, 2)");
}

#[test]
fn a_singular_matrix_has_eigenvalue_zero() {
    assert_eq!(eigen("eigen([[1, 2], [2, 4]])"), "λ = 0: vector(2, -1); λ = 5: vector(1, 2)");
}

#[test]
fn letters_work_in_small_matrices_and_big_ones_are_refused() {
    let text = eigen("eigen([[a, 0], [0, b]])");
    assert_eq!(text.matches("λ =").count(), 2, "{text}");
    assert!(text.contains("≥ 0"), "its roots hold where the discriminant is not negative: {text}");
    let big = format!("eigen([{}])", ["[a, 1, 1, 1]"; 4].join(", "));
    assert!(refused(&big).contains("2×2 and 3×3"), "{}", refused(&big));
}

#[test]
fn what_isnt_a_square_matrix_or_an_eigen_call_says_so() {
    assert!(refused("eigen([[1, 2, 3], [4, 5, 6]])").contains("square"));
    assert!(refused("eigen(5)").contains("matrix"));
    let d = Definitions::default();
    assert_eq!(eigen_call("eigen([[1, 0], [0, 1]]) + 1", &d).unwrap(), None);
    assert_eq!(eigen_call("det([[1, 0], [0, 1]])", &d).unwrap(), None);
    assert!(parse_with("eigen([[1, 0], [0, 1]])", &d).unwrap_err().message.contains("show eigen"));
}

#[test]
fn eigen_lines_are_numbers() {
    let found = eigen_call("eigen([[2, 1], [1, 2]])", &Definitions::default()).unwrap().unwrap();
    let lines = found.lines().unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].value, 1.0);
    assert_eq!(lines[0].directions, vec![vec![1.0, -1.0]]);
    assert_eq!(lines[1].value, 3.0);
}
