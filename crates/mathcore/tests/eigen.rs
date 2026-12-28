//! Step 9f: `eigen(A)` (docs/design/vectors-matrices.md): eigenvalues by `solve`, eigenvectors
//! by fraction-free elimination.

use mathcore::{Coverage, Definitions, Reason, Verdict, eigen_call, parse_definition, parse_with};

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

/// The reason `text` can't be told, which isn't an error: the input is a matrix.
fn cant_tell(text: &str) -> String {
    match eigen_call(text, &Definitions::default()) {
        Ok(Some(Verdict::CantTell(why))) => {
            assert_eq!(why.reason(), Reason::OutsideScope, "{text}");
            why.to_string()
        }
        other => panic!("{text} should be can't tell, gave {other:?}"),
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
    assert!(cant_tell(&big).contains("2×2 and 3×3"), "{}", cant_tell(&big));
}

#[test]
fn what_cant_be_told_keeps_its_reason() {
    assert_eq!(
        cant_tell("eigen([[approx(0.5), 1], [0, 1]])"),
        "solve needs exact numbers (numeric roots are for later)"
    );
}

#[test]
fn an_answer_that_lists_only_some_eigenvalues_says_so() {
    let some = |text: &str| match eigen_call(text, &Definitions::default()) {
        Ok(Some(Verdict::Found(found))) => match found.coverage {
            Coverage::Some(why) => (why.to_string(), found.value.to_string()),
            Coverage::All => panic!("{text}: all of them"),
        },
        other => panic!("{text}: {other:?}"),
    };
    // λ⁵ = 2: the real fifth root is found by undoing the power, the other four aren't listed
    let (why, shown) =
        some("eigen([[0, 0, 0, 0, 2], [1, 0, 0, 0, 0], [0, 1, 0, 0, 0], [0, 0, 1, 0, 0], [0, 0, 0, 1, 0]])");
    assert_eq!(why, "more roots in ℂ, not listed");
    assert!(shown.ends_with("; more roots in ℂ, not listed"), "{shown}");
    // λ⁴ = −2: none is real, which isn't "no eigenvalues"
    let (why, shown) = some("eigen([[0, 0, 0, -2], [1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0]])");
    assert_eq!(why, "more roots in ℂ, not listed");
    assert_eq!(shown, "no real eigenvalues; more roots in ℂ, not listed");
    // λ⁵ − λ − 1 has no formula
    let (why, shown) =
        some("eigen([[0, 0, 0, 0, 1], [1, 0, 0, 0, 1], [0, 1, 0, 0, 0], [0, 0, 1, 0, 0], [0, 0, 0, 1, 0]])");
    assert!(why.starts_with("not solved exactly: "), "{why}");
    assert_eq!(shown, why);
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
    let found = found.into_found().unwrap();
    let lines = found.lines().unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].value, 1.0);
    assert_eq!(lines[0].directions, vec![vec![1.0, -1.0]]);
    assert_eq!(lines[1].value, 3.0);
}

// ---- coverage round (O8j) ---------------------------------------------------------------

/// Every eigenvalue λ of `a` that `text` gives, with each of its directions v, must satisfy
/// A·v = λ·v; the eigenvalues, sorted, must be `values`.
fn check_pairs(text: &str, a: &[&[f64]], values: &[f64]) {
    let found = eigen_call(text, &Definitions::default()).unwrap().unwrap().into_found().unwrap();
    let lines = found.lines().unwrap();
    let mut got: Vec<f64> = lines.iter().map(|l| l.value).collect();
    got.sort_by(f64::total_cmp);
    assert_eq!(got.len(), values.len(), "{text}: {got:?}");
    for (g, v) in got.iter().zip(values) {
        assert!((g - v).abs() < 1e-12, "{text}: {got:?} vs {values:?}");
    }
    for line in &lines {
        assert!(!line.directions.is_empty(), "{text}: λ = {} has no direction", line.value);
        for v in &line.directions {
            assert!(v.iter().any(|x| x.abs() > 1e-9), "{text}: the zero vector is not an eigenvector");
            for (row, expected) in a.iter().zip(v) {
                let av: f64 = row.iter().zip(v).map(|(m, x)| m * x).sum();
                let lv = line.value * expected;
                assert!(
                    (av - lv).abs() < 1e-9 * (1.0 + av.abs()),
                    "{text}: A·v = {av}, λ·v = {lv} at λ = {}",
                    line.value
                );
            }
        }
    }
}

#[test]
fn a_one_by_one_matrix_is_its_own_eigenvalue() {
    assert_eq!(eigen("eigen([[5]])"), "λ = 5: vector(1)");
}

#[test]
fn a_three_by_three_with_a_pair_of_complex_eigenvalues_lists_the_real_one_first() {
    // det(A - λI) = (2 - λ)(λ² + 1): λ = 2 with e₃, and ±i
    let text = eigen("eigen([[0, -1, 0], [1, 0, 0], [0, 0, 2]])");
    assert_eq!(text, "λ = 2: vector(0, 0, 1); in ℂ also: λ = -i or λ = i");
}

#[test]
fn irrational_eigenvalues_of_a_three_by_three_satisfy_av_equals_lambda_v() {
    // [[1, 1], [1, 0]] ⊕ [3]: λ² - λ - 1 = 0 gives (1 ± √5)/2, and 3
    let s5 = 5f64.sqrt();
    check_pairs(
        "eigen([[1, 1, 0], [1, 0, 0], [0, 0, 3]])",
        &[&[1.0, 1.0, 0.0], &[1.0, 0.0, 0.0], &[0.0, 0.0, 3.0]],
        &[(1.0 - s5) / 2.0, (1.0 + s5) / 2.0, 3.0],
    );
    // [[1, 2], [3, 4]]: λ² - 5λ - 2 = 0 gives (5 ± √33)/2
    let s33 = 33f64.sqrt();
    check_pairs(
        "eigen([[1, 2], [3, 4]])",
        &[&[1.0, 2.0], &[3.0, 4.0]],
        &[(5.0 - s33) / 2.0, (5.0 + s33) / 2.0],
    );
}

#[test]
fn a_real_cube_root_eigenvalue_has_its_eigenvector() {
    // the companion matrix of λ³ = 2: v = (λ², λ, 1) since A·v = (2, λ², λ) = λ·v when λ³ = 2
    check_pairs(
        "eigen([[0, 0, 2], [1, 0, 0], [0, 1, 0]])",
        &[&[0.0, 0.0, 2.0], &[1.0, 0.0, 0.0], &[0.0, 1.0, 0.0]],
        &[2f64.cbrt()],
    );
}

#[test]
fn a_real_cube_root_eigenvalue_says_the_complex_pair_exists() {
    // λ³ = 2 has two more roots in ℂ; eigen shows `solve`'s answer, so it lists them too
    let text = eigen("eigen([[0, 0, 2], [1, 0, 0], [0, 1, 0]])");
    assert!(text.contains("in ℂ also: λ = 2^(1/3)*(-1 - sqrt(3)*i)/2"), "{text}");
    assert!(!text.contains("not listed"), "{text}");
}

#[test]
fn repeated_eigenvalues_give_as_many_vectors_as_there_are_independent_ones() {
    // a Jordan block has one direction; the identity has all of them
    assert_eq!(eigen("eigen([[2, 1, 0], [0, 2, 1], [0, 0, 2]])"), "λ = 2: vector(1, 0, 0)");
    assert_eq!(
        eigen("eigen([[1, 0, 0], [0, 1, 0], [0, 0, 1]])"),
        "λ = 1: vector(1, 0, 0), vector(0, 1, 0), vector(0, 0, 1)"
    );
    // [[1, 1], [1, 1]]: λ² - 2λ = 0
    assert_eq!(eigen("eigen([[1, 1], [1, 1]])"), "λ = 0: vector(1, -1); λ = 2: vector(1, 1)");
}

#[test]
fn lambda_is_the_unknown_and_cannot_be_an_entry() {
    let message = refused("eigen([[λ, 1], [1, 1]])");
    assert!(message.contains("uses λ for its unknown"), "{message}");
}

#[test]
fn a_cubic_with_letters_that_has_no_exact_roots_is_reported_unsolved() {
    // a companion matrix (a cubic with no factor in λ); [[a, 1, 0], [1, a, 0], [0, 0, a]] had one
    // since C4l: its eigenvalues are a, a - 1, a + 1
    let text = eigen("eigen([[0, 0, a], [1, 0, b], [0, 1, c]])");
    assert!(text.contains("not solved exactly:"), "{text}");
    assert!(text.ends_with("= 0"), "{text}");
    assert!(!text.contains("vector("), "{text}");
}

#[test]
fn a_defined_matrix_is_read_by_name() {
    let list = [parse_definition("A = [[1, 2], [3, 4]]").unwrap()];
    let (defs, problems) = Definitions::resolve_each(&list);
    assert!(problems.iter().all(Option::is_none));
    let found = eigen_call("eigen(A)", &defs).unwrap().unwrap().to_string();
    assert_eq!(found.matches("λ =").count(), 2, "{found}");
    assert!(found.contains("sqrt(33)"), "{found}");
    // the same as spelled out
    assert_eq!(found, eigen("eigen([[1, 2], [3, 4]])"));
}

#[test]
fn eigenvalues_that_depend_on_the_letters_are_found() {
    // C4l: λ³ - 3aλ² + (3a² - 1)λ - a³ + a = (λ - a)(λ - a - 1)(λ - a + 1)
    let text = eigen("eigen([[a, 1, 0], [1, a, 0], [0, 0, a]])");
    assert!(text.contains("λ = a:") && text.contains("λ = a - 1:") && text.contains("λ = a + 1:"), "{text}");
}

// ---- eigenvectors modulo a factor of the characteristic polynomial ----------------------

/// The companion blocks of `blocks`' cubics or quadratics, side by side: each block has
/// `c₀, c₁, …` in its last column and ones below its diagonal (λⁿ = c₀ + c₁λ + ⋯).
fn companions(blocks: &[&[i64]]) -> String {
    let n: usize = blocks.iter().map(|b| b.len()).sum();
    let mut m = vec![vec![0; n]; n];
    let mut at = 0;
    for block in blocks {
        let size = block.len();
        for (i, c) in block.iter().enumerate() {
            m[at + i][at + size - 1] = *c;
            if i > 0 {
                m[at + i][at + i - 1] = 1;
            }
        }
        at += size;
    }
    let rows: Vec<String> = m.iter().map(|row| format!("{row:?}")).collect();
    format!("eigen([{}])", rows.join(", "))
}

#[test]
fn a_cubic_that_does_not_factor_has_its_eigenvalues_and_vectors() {
    let matrix = "eigen([[2, 1, 0], [1, 2, 1], [0, 1, 3]])";
    let text = eigen(matrix);
    // M2: the first two vectors are shorter with cos²φ = (1 + cos 2φ)/2; the third would
    // be only as short, and stays
    assert_eq!(
        text,
        "λ = 7/3 + 2*sqrt(7)/3*cos(acos(-(sqrt(7)/14))/3 - 4*pi/3) ≈ 0.75302: \
         vector(-2*cos(-4*pi/3 + acos(-sqrt(7)/14)/3)*sqrt(7)/9 + 14*cos(2*(4*pi - acos(-sqrt(7)/14))/3)/9 \
         + 1/3, 2*cos(-4*pi/3 + acos(-sqrt(7)/14)/3)*sqrt(7)/3 - 2/3, 1); \
         λ = 7/3 + 2*sqrt(7)/3*cos(acos(-(sqrt(7)/14))/3 - 2*pi/3) ≈ 2.44504: \
         vector(2*cos(-2*pi/3 + acos(-sqrt(7)/14)/3)*sqrt(7)/9 - 14*cos(2*(2*pi - acos(-sqrt(7)/14))/3)/9 \
         - 1/3, -2*cos(-2*pi/3 + acos(-sqrt(7)/14)/3)*sqrt(7)/3 + 2/3, -1); \
         λ = 7/3 + 2*sqrt(7)/3*cos(acos(-(sqrt(7)/14))/3) ≈ 3.80194: \
         vector(28*cos(acos(-sqrt(7)/14)/3)^2/9 - 2*cos(acos(-sqrt(7)/14)/3)*sqrt(7)/9 - 11/9, \
         2*cos(acos(-sqrt(7)/14)/3)*sqrt(7)/3 - 2/3, 1)"
    );
    check_listed(matrix, 3, 1);
}

#[test]
fn a_cubic_with_one_real_root_gives_one_vector_and_the_complex_pair() {
    assert_eq!(
        eigen("eigen([[1, 2, 0], [0, 1, 3], [1, 0, 1]])"),
        "λ = 1 + 6^(1/3): vector(6^(2/3), 3, 6^(1/3)); in ℂ also: λ = 1 + 6^(1/3)*(-1 - sqrt(3)*i)/2 or \
         λ = 1 + 6^(1/3)*(-1 + sqrt(3)*i)/2"
    );
}

#[test]
fn two_equal_quadratic_blocks_have_two_vectors_each() {
    // this gave "couldn't find the eigenvectors of a repeated eigenvalue"
    assert_eq!(
        eigen("eigen([[1, 1, 0, 0], [1, 0, 0, 0], [0, 0, 1, 1], [0, 0, 1, 0]])"),
        "λ = (1 - sqrt(5))/2: vector((sqrt(5) - 1)/2, -1, 0, 0), vector(0, 0, (sqrt(5) - 1)/2, -1); \
         λ = (1 + sqrt(5))/2: vector((sqrt(5) + 1)/2, 1, 0, 0), vector(0, 0, (sqrt(5) + 1)/2, 1)"
    );
    // coupled, so each has one direction only
    assert_eq!(
        eigen("eigen([[1, 1, 1, 0], [1, 0, 0, 1], [0, 0, 1, 1], [0, 0, 1, 0]])"),
        "λ = (1 - sqrt(5))/2: vector((sqrt(5) - 1)/2, -1, 0, 0); \
         λ = (1 + sqrt(5))/2: vector((sqrt(5) + 1)/2, 1, 0, 0)"
    );
}

/// Every listed pair of the matrix of `text` satisfies A·v = λ·v, v ≠ 0; `vectors` of them
/// for each of `eigenvalues` real eigenvalues.
fn check_listed(text: &str, eigenvalues: usize, vectors: usize) {
    let found = eigen_call(text, &Definitions::default()).unwrap().unwrap().into_found().unwrap();
    let inside = &text["eigen([[".len()..text.len() - "]])".len()];
    let a: Vec<Vec<f64>> =
        inside.split("], [").map(|row| row.split(", ").map(|e| e.parse().unwrap()).collect()).collect();
    let lines = found.lines().unwrap();
    assert_eq!(lines.len(), eigenvalues, "{found}");
    for line in &lines {
        assert_eq!(line.directions.len(), vectors, "{found}");
        for v in &line.directions {
            assert!(v.iter().any(|x| x.abs() > 1e-9), "a zero vector: {found}");
            for (row, x) in a.iter().zip(v) {
                let av: f64 = row.iter().zip(v).map(|(m, y)| m * y).sum();
                assert!((av - line.value * x).abs() < 1e-9 * (1.0 + av.abs()), "{found}");
            }
        }
    }
}

#[test]
fn a_cubic_block_beside_a_number_and_a_squared_cubic() {
    check_listed("eigen([[2, 1, 0, 0], [1, 2, 1, 0], [0, 1, 3, 0], [0, 0, 0, 5]])", 4, 1);
    // (λ³ − 7λ² + 14λ − 7)²: two vectors for each root
    check_listed(
        "eigen([[2, 1, 0, 0, 0, 0], [1, 2, 1, 0, 0, 0], [0, 1, 3, 0, 0, 0], \
         [0, 0, 0, 2, 1, 0], [0, 0, 0, 1, 2, 1], [0, 0, 0, 0, 1, 3]])",
        3,
        2,
    );
}

#[test]
fn a_factor_that_splits_during_elimination_still_gives_each_root_its_vector() {
    // (λ³ − 2)(λ³ + 2) = λ⁶ − 4: `factor` doesn't split off cubics, elimination does
    let text = companions(&[&[2, 0, 0], &[-2, 0, 0]]);
    assert_eq!(
        eigen(&text),
        "λ = -2^(1/3): vector(0, 0, 0, 2^(2/3), -2^(1/3), 1); \
         λ = 2^(1/3): vector(2^(2/3), 2^(1/3), 1, 0, 0, 0); more roots in ℂ, not listed"
    );
    // one block that doesn't split
    check_listed(&companions(&[&[4, 0, 0, 0, 0, 0]]), 2, 1);
}

#[test]
fn a_long_eigenvalue_has_its_decimal() {
    let text = eigen("eigen([[1, 2, 3], [4, 5, 6], [7, 8, 9]])");
    assert!(text.starts_with("λ = (15 - 3*sqrt(33))/2 ≈ -1.11684: "), "{text}");
    assert!(text.contains("λ = 0: vector(1, -2, 1)"), "{text}");
}

#[test]
fn quadratic_eigenvectors_have_no_common_factor() {
    assert_eq!(
        eigen("eigen([[1, 2], [3, 4]])"),
        "λ = (5 - sqrt(33))/2: vector(sqrt(33)/2 + 1.5, -3); λ = (5 + sqrt(33))/2: vector(sqrt(33)/2 - 1.5, 3)"
    );
    assert_eq!(
        eigen("eigen([[-4, 4, -2], [2, 0, -3], [0, 0, 2]])"),
        "λ = -2 - 2*sqrt(3): vector(2*sqrt(3) + 2, -2, 0); λ = -2 + 2*sqrt(3): vector(2*sqrt(3) - 2, 2, 0); \
         λ = 2: vector(8, 11, -2)"
    );
}
