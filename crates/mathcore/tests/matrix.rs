//! Step 9d: matrices as values (docs/design/vectors-matrices.md, decisions 1, 2, 4).

use mathcore::{
    Definition, Definitions, compile, expand_calculus, parse_definition, parse_matrix, parse_shaped,
    parse_with,
};

fn defs(texts: &[&str]) -> Definitions {
    let list: Vec<Definition> = texts.iter().map(|t| parse_definition(t).unwrap()).collect();
    let (defs, problems) = Definitions::resolve_each(&list);
    assert!(
        problems.iter().all(Option::is_none),
        "{:?}",
        problems.iter().map(|p| p.as_ref().map(ToString::to_string)).collect::<Vec<_>>()
    );
    defs
}

/// `text` as a matrix, printed (its conditions after it).
fn m(text: &str, d: &Definitions) -> String {
    match parse_matrix(text, d) {
        Ok(Some(matrix)) => matrix.to_string(),
        Ok(None) => panic!("{text} isn't a matrix"),
        Err(e) => panic!("{text}: {e}"),
    }
}

/// `text` as a number, printed.
fn n(text: &str, d: &Definitions) -> String {
    parse_with(text, d).unwrap_or_else(|e| panic!("{text}: {e}")).to_string()
}

/// The message of `text`, which must fail as a matrix or as a number.
fn error(text: &str, d: &Definitions) -> String {
    match parse_matrix(text, d) {
        Err(e) => e.message,
        Ok(Some(matrix)) => panic!("{text} should fail, gave {matrix}"),
        Ok(None) => parse_with(text, d).map(|e| panic!("{text} should fail, gave {e}")).unwrap_err().message,
    }
}

#[test]
fn both_ways_of_writing_a_matrix_read_as_the_same_one() {
    let d = Definitions::default();
    assert_eq!(m("[[1, 2], [3, 4]]", &d), "[[1, 2], [3, 4]]");
    assert_eq!(m("[1, 2; 3, 4]", &d), "[[1, 2], [3, 4]]");
    assert_eq!(m("[1, 2, 3;]", &d), "[[1, 2, 3]]");
    assert_eq!(m("[[1, 2, 3]]", &d), "[[1, 2, 3]]");
    assert_eq!(m("[[1/2, -x], [a + 1, 0]]", &d), "[[0.5, -x], [a + 1, 0]]");
}

#[test]
fn a_bare_list_and_ragged_rows_are_refused_with_a_message() {
    let d = Definitions::default();
    assert!(error("[1, 2, 3]", &d).contains("[[1, 2, 3]] or [1, 2, 3;]"));
    assert!(error("[[1, 2], [3]]", &d).contains("same length: row 1 has 2 entries and row 2 has 1"));
    assert!(error("[1, 2; 3]", &d).contains("same length"));
    assert!(error("[[1, 2], 3]", &d).contains("Expected '['"));
    assert!(error("[]", &d).contains("Unexpected"));
    assert!(error("[[1, 2]", &d).contains("Expected ']'"));
}

#[test]
fn a_matrix_is_at_most_eight_by_eight() {
    let d = Definitions::default();
    let row = |len: usize| format!("[{}]", vec!["1"; len].join(", "));
    let grid = |rows: usize, columns: usize| format!("[{}]", vec![row(columns); rows].join(", "));
    assert!(parse_matrix(&grid(8, 8), &d).is_ok());
    assert!(error(&grid(9, 1), &d).contains("at most 8 rows"));
    assert!(error(&grid(1, 9), &d).contains("at most 8 rows"));
    assert!(error(&format!("[{}]", ["1"; 9].join(", ") + ";"), &d).contains("at most 8"));
}

#[test]
fn arithmetic_goes_entry_by_entry() {
    let d = defs(&["A = [[1, 2], [3, 4]]", "B = [1, 0; 2, 5]", "C = [[1, 2, 3], [4, 5, 6]]"]);
    assert_eq!(m("A + B", &d), "[[2, 2], [5, 9]]");
    assert_eq!(m("A - B", &d), "[[0, 2], [1, -1]]");
    assert_eq!(m("2*A", &d), "[[2, 4], [6, 8]]");
    assert_eq!(m("A*2", &d), m("2*A", &d));
    assert_eq!(m("-A", &d), "[[-1, -2], [-3, -4]]");
    assert_eq!(m("A/3", &d), "[[1/3, 2/3], [1, 4/3]]");
    assert_eq!(m("A*B", &d), "[[5, 10], [11, 20]]");
    assert_eq!(m("B*A", &d), "[[1, 2], [17, 24]]");
    assert_eq!(m("A*C", &d), "[[9, 12, 15], [19, 26, 33]]");
    assert_eq!(m("transpose(C)", &d), "[[1, 4], [2, 5], [3, 6]]");
}

#[test]
fn a_matrix_moves_a_vector_or_a_point() {
    let d = defs(&[
        "A = [[0, -1], [1, 0]]",
        "v = vector(1, 2)",
        "P = (1, 2)",
        "M = [[1, 0, 0], [0, 2, 0], [0, 0, 3]]",
    ]);
    let shaped = |text: &str| {
        let s = parse_shaped(text, &d).unwrap().unwrap();
        format!(
            "{}({})",
            s.tag().word(),
            s.parts().iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
        )
    };
    assert_eq!(shaped("A*v"), "vector(-2, 1)");
    assert_eq!(shaped("A*P"), "point(-2, 1)");
    assert_eq!(shaped("M*vector(1, 1, 1)"), "vector(1, 2, 3)");
    assert_eq!(shaped("A*A*v"), "vector(-1, -2)");
}

#[test]
fn determinant_inverse_rank_and_rref() {
    let d = defs(&["A = [[1, 2], [3, 4]]", "S = [[1, 2], [2, 4]]", "C = [[1, 2, 3], [4, 5, 6]]"]);
    assert_eq!(n("det(A)", &d), "-2");
    assert_eq!(n("det(S)", &d), "0");
    assert_eq!(n("det([[0, 1], [1, 0]])", &d), "-1");
    assert_eq!(n("det([[1, 2, 3], [4, 5, 6], [7, 8, 10]])", &d), "-3");
    assert_eq!(n("det([[0, 1, 0], [0, 0, 1], [1, 0, 0]])", &d), "1");
    assert_eq!(m("inverse(A)", &d), "[[-2, 1], [1.5, -0.5]]");
    assert_eq!(m("A*inverse(A)", &d), "[[1, 0], [0, 1]]");
    assert_eq!(
        m("inverse([[1, 2, 0], [0, 1, 3], [1, 0, 1]])", &d),
        "[[1/7, -2/7, 6/7], [3/7, 1/7, -3/7], [-1/7, 2/7, 1/7]]"
    );
    assert_eq!(n("rank(A)", &d), "2");
    assert_eq!(n("rank(S)", &d), "1");
    assert_eq!(n("rank(C)", &d), "2");
    assert_eq!(m("rref(C)", &d), "[[1, 0, -1], [0, 1, 2]]");
    assert_eq!(m("rref(S)", &d), "[[1, 2], [0, 0]]");
    assert_eq!(m("rref([[1, 2, 3], [2, 4, 6], [1, 1, 1]])", &d), "[[1, 0, -1], [0, 1, 2], [0, 0, 0]]");
}

#[test]
fn symbolic_entries_give_answers_with_their_condition() {
    let d = Definitions::default();
    assert_eq!(n("det([[a, b], [c, d]])", &d), "a*d - b*c");
    assert_eq!(
        m("inverse([[a, b], [c, d]])", &d),
        "[[d/(a*d - b*c), -b/(a*d - b*c)], [-c/(a*d - b*c), a/(a*d - b*c)]] {a*d - b*c ≠ 0}"
    );
    assert_eq!(n("inverse([[a, b], [c, d]])[1, 1]", &d), "d/(a*d - b*c) {a*d - b*c ≠ 0}");
    assert_eq!(m("rref([[a, 1], [1, -1]])", &d), "[[1, 0], [0, 1]] {a + 1 ≠ 0}");
    assert_eq!(n("rank([[a, b], [c, d]])", &d), "2 {a*d - b*c ≠ 0}");
    // a number's determinant needs no condition
    assert_eq!(m("inverse([[2, 0], [0, 4]])", &d), "[[0.5, 0], [0, 0.25]]");
}

#[test]
fn entries_are_counted_from_one() {
    let d = defs(&["A = [[1, 2], [3, 4]]"]);
    assert_eq!(n("A[1, 2]", &d), "2");
    assert_eq!(n("A[2, 1] + A[2, 2]", &d), "3 + 4");
    assert_eq!(n("(A*A)[1, 1]", &d), "7");
    assert!(error("A[3, 1]", &d).contains("A is 2×2 (rows × columns): it has no entry A[3, 1]"));
    assert!(error("A[0, 1]", &d).contains("from 1 to 8"));
    assert!(error("A[1]", &d).contains("Expected ','"));
}

#[test]
fn a_shape_mismatch_names_both_shapes() {
    let d =
        defs(&["A = [[1, 2], [3, 4]]", "C = [[1, 2, 3], [4, 5, 6]]", "v = vector(1, 2, 3)", "P = (1, 2)"]);
    assert_eq!(error("C*A", &d), "C*A needs C's columns to be A's rows; C is ℝ^(2×3), A is ℝ^(2×2)");
    assert_eq!(error("A + C", &d), "A + C needs two values of the same shape; A is ℝ^(2×2), C is ℝ^(2×3)");
    assert_eq!(error("A*v", &d), "A*v needs A's columns to be v's size; A is ℝ^(2×2), v is ℝ³");
    assert_eq!(error("v*A", &d), "v*A needs the matrix first: A*v; v is ℝ³, A is ℝ^(2×2)");
    assert_eq!(error("A + 1", &d), "a sum needs two values of the same shape; A is ℝ^(2×2), the number is ℝ");
    assert!(error("A + P", &d).contains("(to multiply them: A*P)"));
    assert_eq!(error("det(C)", &d), "det needs a square matrix ℝ^(n×n); C is ℝ^(2×3)");
    assert!(error("inverse(C)", &d).contains("square"));
    assert_eq!(error("det(3)", &d), "det needs a square matrix ℝ^(n×n); the number is ℝ");
    assert!(error("det(A, A)", &d).contains("takes one matrix"));
    assert_eq!(error("inverse([[1, 2], [2, 4]])", &d), "the matrix has no inverse: its determinant is 0");
}

#[test]
fn an_operand_that_is_not_a_name_is_named_by_its_kind() {
    let d = defs(&["A = [[1, 2], [3, 4]]", "C = [[1, 2, 3], [4, 5, 6]]", "v = vector(1, 2, 3)"]);
    assert_eq!(
        error("[[1, 0, 0], [0, 2, 0], [0, 0, 3]]*vector(1, 2)", &d),
        "a product needs the matrix's columns to be the vector's size; the matrix is ℝ^(3×3), the vector is ℝ²"
    );
    assert_eq!(
        error("A*(1, 2, 3)", &d),
        "a product needs A's columns to be the point's size; A is ℝ^(2×2), the point is ℝ³"
    );
    assert_eq!(
        error("[[1, 2], [3, 4]]*v", &d),
        "a product needs the matrix's columns to be v's size; the matrix is ℝ^(2×2), v is ℝ³"
    );
    assert_eq!(
        error("C*[[1, 2], [3, 4]]", &d),
        "a product needs C's columns to be the matrix's rows; C is ℝ^(2×3), the matrix is ℝ^(2×2)"
    );
    assert_eq!(
        error("[[1, 2]] + A", &d),
        "a sum needs two values of the same shape; the matrix is ℝ^(1×2), A is ℝ^(2×2)"
    );
    assert_eq!(
        error("(1, 2)*A", &d),
        "a product needs the matrix first: A*point; the point is ℝ², A is ℝ^(2×2)"
    );
    assert_eq!(
        error("vector(1, 2) + A", &d),
        "a sum needs two values of the same shape (to multiply them: A*vector); the vector is ℝ², A is ℝ^(2×2)"
    );
}

#[test]
fn a_matrix_to_a_whole_power() {
    let d = defs(&[
        "A = [[1, 2], [3, 4]]",
        "F = [[1, 1], [1, 0]]",
        "N = [[0, 1], [-1, 0]]",
        "C = [[1, 2, 3], [4, 5, 6]]",
    ]);
    assert_eq!(m("A^0", &d), "[[1, 0], [0, 1]]");
    assert_eq!(m("A^1", &d), "[[1, 2], [3, 4]]");
    assert_eq!(m("A^2", &d), "[[7, 10], [15, 22]]");
    assert_eq!(m("A^3", &d), m("A*A*A", &d));
    assert_eq!(m("A^5", &d), m("A*A*A*A*A", &d));
    assert_eq!(m("A^-1", &d), m("inverse(A)", &d));
    assert_eq!(m("A^-2", &d), m("inverse(A)*inverse(A)", &d));
    assert_eq!(m("(A^-1)*A", &d), "[[1, 0], [0, 1]]");
    assert_eq!(m("F^10", &d), "[[89, 55], [55, 34]]");
    assert_eq!(m("N^4", &d), "[[1, 0], [0, 1]]");
    assert_eq!(m("2*A^2", &d), "[[14, 20], [30, 44]]");
    // an expression as the matrix, and a symbolic one
    assert_eq!(m("[[1, 1], [0, 1]]^3", &d), "[[1, 3], [0, 1]]");
    assert_eq!(m("[[a, 0], [0, b]]^2", &d), "[[a^2, 0], [0, b^2]]");
    // a power of a matrix with a condition keeps it
    assert_eq!(m("[[a, 1], [1, -1]]^-1", &d), m("inverse([[a, 1], [1, -1]])", &d));
    // F^500 has entries of over a hundred digits: exact, not approximate, and the same as
    // two F^250
    let big = m("F^500", &d);
    assert!(big.len() > 200 && !big.contains('e') && !big.contains('.'), "{big}");
    assert_eq!(big, m("F^250*F^250", &d));
    assert_eq!(m("A^-0", &d), "[[1, 0], [0, 1]]");
}

#[test]
fn a_matrix_power_that_cannot_be_worked_out_is_a_message() {
    let d = defs(&["A = [[1, 2], [3, 4]]", "C = [[1, 2, 3], [4, 5, 6]]", "S = [[1, 2], [2, 4]]"]);
    assert_eq!(error("C^2", &d), "C^2 needs a square matrix, and C is 2×3");
    assert_eq!(error("C^-1", &d), "C^-1 needs a square matrix, and C is 2×3");
    assert!(error("A^n", &d).contains("a matrix is raised only to a whole number"));
    assert!(error("A^(1/2)", &d).contains("whole number"));
    assert!(error("A^0.5", &d).contains("whole number"));
    assert!(error("A^x", &d).contains("A^2, A^-1"));
    assert!(error("A^2000", &d).contains("at most 1024"));
    assert!(error("A^-2000", &d).contains("at most 1024"));
    assert_eq!(error("S^-1", &d), "S has no inverse: its determinant is 0");
    assert!(error("2^A", &d).contains("can't be divided by or raised to a matrix"));
    assert!(error("A^A", &d).contains("can't be divided by or raised to a matrix"));
    // entries that grow past the numbers' limit are refused, not computed forever
    assert!(error("[[10^300, 1], [1, 1]]^1024", &d).contains("too big"));
}

#[test]
fn a_matrix_is_not_a_number() {
    let d = defs(&["A = [[1, 2], [3, 4]]"]);
    assert!(error("A + 1", &d).contains("A is ℝ^(2×2), the number is ℝ"));
    assert!(parse_with("A", &d).unwrap_err().message.contains("A is a 2×2 matrix, not a number"));
    assert!(parse_with("[[1, 2]]", &d).unwrap_err().message.contains("matrix"));
    assert!(parse_with("2*A + x", &d).is_err());
}

#[test]
fn a_matrix_is_constant_and_follows_its_sliders() {
    let list: Vec<Definition> =
        ["a = 2", "A = [[a, 1], [0, a + 1]]"].iter().map(|t| parse_definition(t).unwrap()).collect();
    let (d, problems) = Definitions::resolve_each(&list);
    assert!(problems.iter().all(Option::is_none));
    assert_eq!(d.matrix("A").unwrap().to_string(), "[[2, 1], [0, 3]]");
    assert_eq!(d.matrices().get("A"), Some(&(2, 2)));
    // a letter that isn't defined can't be in a defined matrix
    let bad = [parse_definition("B = [[x, 1], [0, 1]]").unwrap()];
    let (_, problems) = Definitions::resolve_each(&bad);
    assert!(problems[0].as_ref().unwrap().to_string().contains("a matrix is constant"));
}

#[test]
fn dividing_a_matrix_by_zero_is_an_error_exactly_or_as_a_number() {
    let d = defs(&["A = [[1, 2], [3, 4]]", "c = 0"]);
    for text in ["A/0", "A/0.0", "A/(1 - 1)", "A/c", "A/sin(0)", "[[1, 2], [3, 4]]/0"] {
        assert_eq!(error(text, &d), "division by zero", "{text}");
    }
    // other divisors still work
    assert_eq!(m("A/2", &d), "[[0.5, 1], [1.5, 2]]");
}

#[test]
fn entries_with_i_or_a_denominator_are_refused_by_elimination_only() {
    let d = Definitions::default();
    assert!(error("det([[i, 1], [1, i]])", &d).contains("i in it"));
    assert!(error("inverse([[1/a, 1], [1, 1]])", &d).contains("polynomial"));
    // the arithmetic is fine with both
    assert_eq!(m("[[i, 1], [1, i]]*[[1, 0], [0, 1]]", &d), "[[i, 1], [1, i]]");
}

// ---- coverage round (O8j): what the first tests left out ----------------------------

#[test]
fn a_matrix_built_from_nothing_or_nothing_in_a_row_is_refused() {
    use mathcore::Matrix;
    let empty = "a matrix has at least one row and one column";
    assert_eq!(Matrix::new(vec![]).unwrap_err().message, empty);
    assert_eq!(Matrix::new(vec![vec![]]).unwrap_err().message, empty);
    let x = || mathcore::parse("x").unwrap();
    assert_eq!(
        Matrix::new(vec![vec![x(); 9]]).unwrap_err().message,
        "a matrix has at most 8 rows and 8 columns, not 1 × 9"
    );
    assert_eq!(
        Matrix::new(vec![vec![x(), x()], vec![x()]]).unwrap_err().message,
        "the rows of a matrix are the same length: row 1 has 2 entries and row 2 has 1"
    );
    let jacobian = Matrix::jacobian(&[], &["x".to_string()]).unwrap_err().message;
    assert_eq!(jacobian, "jacobian needs at least one function and one variable");
    assert!(Matrix::jacobian(&[x()], &[]).is_err());
}

#[test]
fn a_determinant_with_a_denominator_is_worked_by_cofactors() {
    let d = Definitions::default();
    // 1×1
    assert_eq!(n("det([[1/x]])", &d), "1/x");
    // 2×2: ad - bc = (1/x)·x - 2·3 = 1 - 6
    assert_eq!(n("det([[1/x, 2], [3, x]])", &d), "-5 {x ≠ 0}");
    // 3×3 along the first row: diagonal 1/x, 2, 3
    assert_eq!(n("det([[1/x, 0, 0], [0, 2, 0], [0, 0, 3]])", &d), "6/x");
    // (1/x)(2x - 1) - 1·(x - 0) + 0 = 2 - 1/x - x
    assert_eq!(n("det([[1/x, 1, 0], [1, 2, 1], [0, 1, x]])", &d), "-x - 1/x + 2");
    // a 4×4 has no cofactor fallback
    let four = "det([[1/x, 1, 0, 0], [1, 2, 1, 0], [0, 1, x, 0], [0, 0, 0, 1]])";
    assert!(error(four, &d).contains("polynomial"), "{}", error(four, &d));
    // and i in a matrix is refused whatever its size
    assert!(error("det([[i, 1/x], [1, 2]])", &d).contains("i in it"));
}

#[test]
fn a_negative_power_is_the_power_of_the_inverse() {
    let d = defs(&["A = [[1, 2], [3, 4]]"]);
    let inverse = "[[-2, 1], [1.5, -0.5]]";
    assert_eq!(m("A^(-1)", &d), inverse);
    assert_eq!(m("A^-1", &d), inverse);
    // inverse² by hand: [[4 + 1.5, -2 - 0.5], [-3 - 0.75, 1.5 + 0.25]]
    assert_eq!(m("A^(-2)", &d), "[[5.5, -2.5], [-3.75, 1.75]]");
    assert_eq!(m("A^(-2)*A*A", &d), "[[1, 0], [0, 1]]");
}

#[test]
fn a_matrix_as_numbers_for_drawing() {
    use mathcore::{Matrix, parse};
    let numbers = |entries: Vec<Vec<&str>>| {
        Matrix::new(entries.iter().map(|r| r.iter().map(|t| parse(t).unwrap()).collect()).collect())
            .unwrap()
            .numbers()
    };
    let found = numbers(vec![vec!["sqrt(2)", "pi"], vec!["1/2", "-3"]]).unwrap();
    assert_eq!(found, [[2f64.sqrt(), std::f64::consts::PI], [0.5, -3.0]]);
    // a letter has no value, and ln(0) is not finite: each says which entry
    assert!(numbers(vec![vec!["1", "x"]]).unwrap_err().message.starts_with("entry [1, 2] isn't a number"));
    assert_eq!(
        numbers(vec![vec!["ln(0)"]]).unwrap_err().message,
        "entry [1, 1], ln(0), isn't a finite number"
    );
}

#[test]
fn what_is_not_a_matrix_or_not_a_vector_is_said_so_in_arithmetic() {
    let d = defs(&["A = [[1, 2], [3, 4]]", "v = vector(1, 2)", "w = vector(3, 4)", "f(x, y) = x^2*y"]);
    // entries of something that isn't a matrix
    assert_eq!(
        error("v[1, 2]", &d),
        "v isn't a matrix, so it has no entries [row, column]: use .x for a coordinate"
    );
    assert!(error("(1, 2)[1, 1]", &d).starts_with("this isn't a matrix"));
    // a matrix entry that isn't a number
    assert!(error("[[1, (1, 2)]]", &d).starts_with("a matrix's entries are numbers or formulas:"));
    // a number and a matrix
    assert_eq!(error("3 + A", &d), "a sum needs two values of the same shape; the number is ℝ, A is ℝ^(2×2)");
    assert_eq!(error("3/A", &d), "a number can't be divided by or raised to a matrix: use inverse(A)");
    assert_eq!(error("2^A", &d), "a number can't be divided by or raised to a matrix: use inverse(A)");
    // two vectors
    assert_eq!(error("v/w", &d), "a vector can't be divided by or raised to a vector");
    assert_eq!(error("v^w", &d), "a vector can't be divided by or raised to a vector");
    // a vector field is not a vector, and a matrix is not a field's argument
    assert!(
        error("grad(f)", &d).contains("grad(…) is a field in x, y: name its variables, g(x, y) = grad(…)")
    );
    assert_eq!(error("grad(A)", &d), "a matrix isn't a vector: use A*v, or A[1, 2] for an entry");
}

#[test]
fn a_jacobian_renames_its_variables_and_checks_their_number() {
    let d = defs(&["f(x, y) = x^2*y", "F(x, y) = (x^2*y, x + sin(y))", "H(x, y, z) = (x, y, z)"]);
    // F in the variables s, t: the same partials, written in them
    assert_eq!(m("jacobian(F, s, t)", &d), "[[2*s*t, s^2], [1, cos(t)]]");
    assert_eq!(m("jacobian(f, s, t)", &d), "[[2*s*t, s^2]]");
    // the other order of x and y is the same functions of their arguments by position
    assert_eq!(m("jacobian(F, y, x)", &d), "[[2*x*y, y^2], [1, cos(x)]]");
    // a field and a function together: all their components, one row each
    assert_eq!(m("jacobian(F, f, x, y)", &d), "[[2*x*y, x^2], [1, cos(y)], [2*x*y, x^2]]");
    assert_eq!(m("jacobian(H, a, b, c)", &d), "[[1, 0, 0], [0, 1, 0], [0, 0, 1]]");
    // the number of variables must be the function's
    assert_eq!(
        error("jacobian(F, x)", &d),
        "this is a function of 2 variable(s) (x, y), and jacobian is taken in x"
    );
    assert!(error("jacobian(F, x, y, z)", &d).contains("jacobian is taken in x, y, z"));
}

#[test]
fn badly_written_matrices_and_entries_say_how_to_write_them() {
    let d = defs(&["A = [[1, 2], [3, 4]]"]);
    assert!(
        error("[1, 2; 3)]", &d).contains("Expected ',', ';' or ']' in a matrix"),
        "{}",
        error("[1, 2; 3)]", &d)
    );
    assert!(error("A[1.5, 1]", &d).contains("whole numbers from 1 to 8"), "{}", error("A[1.5, 1]", &d));
    assert!(error("A[x, 1]", &d).contains("A[row, column]"), "{}", error("A[x, 1]", &d));
}

/// A matrix of symbols times its inverse is I, the determinant's condition kept
/// (`simplify` puts an entry's terms over one denominator).
#[test]
fn a_matrix_of_symbols_times_its_inverse_is_the_identity() {
    let d = Definitions::default();
    let a = "[[a, b], [c, d]]";
    let identity = "[[1, 0], [0, 1]] {a*d - b*c ≠ 0}";
    assert_eq!(m(&format!("{a}*inverse({a})"), &d), identity);
    assert_eq!(m(&format!("inverse({a})*{a}"), &d), identity);
    let b = "[[x, 1], [1, x]]";
    assert_eq!(m(&format!("inverse({b})*{b}"), &d), "[[1, 0], [0, 1]] {x - 1 ≠ 0} {x + 1 ≠ 0}");
    let c = "[[a, b, c], [d, e, f], [g, h, k]]";
    assert!(m(&format!("{c}*inverse({c})"), &d).starts_with("[[1, 0, 0], [0, 1, 0], [0, 0, 1]] {"));
}

/// Jacobi's formula, d/dt det A = tr(adj(A)·A′) (the open item in derivatives.md): checked
/// against expanding the determinant first and differentiating that formula directly, for
/// a 2×2 and a 3×3 of varied functions of t, not just numbers. The two paths' cofactor
/// expansions needn't print alike (as two `diff`s of the same mixed partial needn't,
/// "hessdet's J path form" above), so this compares both at sample points rather than by
/// text, as `rootsum.rs` and the dual numbers do. The adjugate form needs no guard that A
/// is invertible (unlike det(A)·tr(A⁻¹A′)): `determinant_derivative` never adds a condition
/// that the direct path doesn't also need.
#[test]
fn jacobis_formula_agrees_with_the_expanded_determinant() {
    let d = Definitions::default();
    let points = [-2.3, -1.0, -0.4, 0.0, 0.7, 1.0, 2.1, 3.5];
    let agrees = |text: &str| {
        let matrix = parse_matrix(text, &d).unwrap_or_else(|e| panic!("{text}: {e}")).expect("a matrix");
        let direct =
            parse_with(&format!("diff(det({text}), t)"), &d).unwrap_or_else(|e| panic!("{text}: {e}"));
        let direct = expand_calculus(&direct).unwrap_or_else(|e| panic!("{text}: {e}"));
        let jacobi = matrix.determinant_derivative("t", "A").unwrap_or_else(|e| panic!("{text}: {e}"));
        assert!(matrix.conditions().is_empty(), "{text}: no guard expected, got {:?}", matrix.conditions());
        let direct = compile(&direct, &["t"]).unwrap_or_else(|e| panic!("{text}: {e}"));
        let jacobi = compile(&jacobi, &["t"]).unwrap_or_else(|e| panic!("{text}: {e}"));
        for &t in &points {
            let (by_direct, by_jacobi) = (direct.eval(&[t]), jacobi.eval(&[t]));
            assert!(
                (by_direct - by_jacobi).abs() < 1e-8,
                "{text} at t = {t}: expanding first gives {by_direct}, Jacobi's formula {by_jacobi}"
            );
        }
    };
    agrees("[[t, t^2], [sin(t), cos(t)]]");
    agrees("[[t^2, 1], [3, t]]");
    agrees("[[t, t^2, 1], [1, t, t^2], [t^2, 1, t]]");
    agrees("[[sin(t), cos(t), t], [t, sin(t), cos(t)], [cos(t), t, sin(t)]]");
}

// M1: `inverse` of 7×7 and 8×8 matrices of exact fractions answers (the user, 2026-12-28);
// with a letter it is `fraction_free`'s, which takes 13 columns at most.

/// `A = …` for an n×n matrix of `entry(row, column)`.
fn square(n: usize, entry: impl Fn(usize, usize) -> String) -> String {
    let row = |i| format!("[{}]", (0..n).map(|j| entry(i, j)).collect::<Vec<_>>().join(", "));
    format!("A = [{}]", (0..n).map(row).collect::<Vec<_>>().join(", "))
}

fn identity(n: usize) -> String {
    let text = square(n, |i, j| u8::from(i == j).to_string());
    text["A = ".len()..].to_string()
}

#[test]
fn a_seven_by_seven_and_an_eight_by_eight_are_inverted() {
    for n in [7, 8] {
        // a fraction in every entry, the diagonal far the largest
        let d = defs(&[&square(n, |i, j| {
            if i == j { format!("{}/7", 500 + i) } else { format!("{}/{}", (i * 5 + j * 3) % 9, j + 2) }
        })]);
        assert_eq!(m("A*inverse(A)", &d), identity(n), "{n}");
        assert_eq!(m("inverse(A)*A", &d), identity(n), "{n}");
        assert_eq!(m("A*A^-1", &d), identity(n), "{n}");
    }
}

#[test]
fn a_singular_eight_by_eight_has_no_inverse() {
    // the last row is the first: 0, 1, 2, … 7
    let d = defs(&[&square(8, |i, j| (if i % 7 == 0 { j } else { usize::from(i == j) }).to_string())]);
    assert_eq!(error("inverse(A)", &d), "A has no inverse: its determinant is 0");
    assert_eq!(n("det(A)", &d), "0");
}

#[test]
fn a_seven_by_seven_with_a_letter_is_refused_as_before() {
    // a matrix with letters is written out: a definition can't have one
    let text = square(7, |i, j| if i + j == 0 { "a".to_string() } else { u8::from(i == j).to_string() });
    let found = error(&format!("inverse({})", &text["A = ".len()..]), &Definitions::default());
    assert_eq!(found, "inverse: elimination takes a matrix of at most 12 rows and 13 columns");
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(32))]

    #[test]
    fn large_inverses_of_random_fractions(
        n in 7usize..=8,
        parts in proptest::collection::vec((-9i64..=9, 1i64..=9), 64),
    ) {
        // the diagonal outweighs its row, so there is an inverse
        let d = defs(&[&square(n, |i, j| {
            let (a, b) = parts[i * 8 + j];
            if i == j { format!("{}", 100 + a) } else { format!("{a}/{b}") }
        })]);
        proptest::prop_assert_eq!(m("A*inverse(A)", &d), identity(n));
    }
}

