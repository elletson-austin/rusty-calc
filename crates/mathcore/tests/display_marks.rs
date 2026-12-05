//! `vec(p)`, `ihat`, `jhat`, `khat`: marks for the display column (display.md, decision 6).

use mathcore::{
    Constant, Definitions, Expr, Tok, UNIT_VECTORS, parse, parse_definition, parse_with, tokenize,
};

#[test]
fn vec_means_what_is_inside() {
    assert_eq!(parse("vec(x)").unwrap(), parse("x").unwrap());
    assert_eq!(parse("vec(x + 1) * 2").unwrap(), parse("(x + 1) * 2").unwrap());
    assert_eq!(parse("vec(3)").unwrap(), Expr::int(3));
    assert!(parse("vec(x, y)").is_err());
    assert!(parse("vec()").is_err());
}

#[test]
fn unit_vector_names_are_one_name_each() {
    for name in UNIT_VECTORS {
        let tokens = tokenize(name).unwrap();
        assert_eq!(tokens.len(), 2, "{name}: one name and the end"); // Eof
        assert_eq!(tokens[0].tok, Tok::Variable(name.to_string()));
    }
    assert_eq!(UNIT_VECTORS, ["ihat", "jhat", "khat"]);
}

#[test]
fn plain_i_stays_the_square_root_of_minus_one() {
    let tokens = tokenize("i").unwrap();
    assert_eq!(tokens[0].tok, Tok::Constant(Constant::I));
    // and next to others: i*hat-like letters are still separate names
    let tokens = tokenize("ih").unwrap();
    assert_eq!(tokens[0].tok, Tok::Constant(Constant::I));
}

#[test]
fn a_unit_vector_in_a_formula_says_what_it_is() {
    for name in UNIT_VECTORS {
        let error = parse(&format!("2*{name}")).expect_err("not a number");
        assert!(error.message.contains("unit vector"), "{}", error.message);
    }
}

#[test]
fn the_new_names_cannot_be_defined() {
    for name in ["vec", "vector", "ihat", "jhat", "khat", "det", "inverse", "transpose", "rref", "rank"] {
        assert!(parse_definition(&format!("{name} = 2")).is_err(), "{name} is reserved");
    }
    // a name that only starts with one is still free
    assert!(parse_definition("vectors = 2").is_ok()); // `vector` itself is a word since Step 9c
    let defs = Definitions::default();
    assert!(parse_with("hat + 1", &defs).is_ok());
}
