// Complex numbers as vec2<f32> (re, im), after the real helpers. See complex.rs for what
// the values mean.
const rc_pi = 3.14159265f;
const rc_half_pi = 1.57079633f;

fn rc_cnan() -> vec2<f32> { return vec2<f32>(rc_nan(), rc_nan()); }
fn rc_cfinite(z: vec2<f32>) -> bool { return rc_finite(z.x) && rc_finite(z.y); }
fn rc_cisnan(z: vec2<f32>) -> bool { return rc_isnan(z.x) || rc_isnan(z.y); }
fn rc_creal(z: vec2<f32>) -> bool { return z.y == 0.0f && !rc_isnan(z.x); }
fn rc_cnonzero(z: vec2<f32>) -> bool { return rc_cfinite(z) && (z.x != 0.0f || z.y != 0.0f); }
fn rc_cwhole(z: vec2<f32>) -> bool { return rc_creal(z) && rc_finite(z.x) && floor(z.x) == z.x; }
fn rc_cnot_whole(z: vec2<f32>) -> bool { return rc_creal(z) && rc_finite(z.x) && floor(z.x) != z.x; }

fn rc_cmul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// Smith's division: no squares, so no overflow before the answer's own. By 0: undefined.
fn rc_cdiv(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    if (b.x == 0.0f && b.y == 0.0f) { return rc_cnan(); }
    if (abs(b.x) >= abs(b.y)) {
        let r = b.y / b.x;
        let d = b.x + b.y * r;
        return vec2<f32>((a.x + a.y * r) / d, (a.y - a.x * r) / d);
    }
    let r = b.x / b.y;
    let d = b.x * r + b.y;
    return vec2<f32>((a.x * r + a.y) / d, (a.y * r - a.x) / d);
}

fn rc_cinv(z: vec2<f32>) -> vec2<f32> { return rc_cdiv(vec2<f32>(1.0f, 0.0f), z); }

// |z|, scaled so the squares don't overflow.
fn rc_cabs(z: vec2<f32>) -> f32 {
    if (rc_cisnan(z)) { return rc_nan(); }
    if (z.y == 0.0f) { return abs(z.x); }
    if (z.x == 0.0f) { return abs(z.y); }
    let m = max(abs(z.x), abs(z.y));
    if (!rc_finite(m)) { return rc_inf(); }
    let u = z / m;
    return m * sqrt(u.x * u.x + u.y * u.y);
}

// The argument in (-pi, pi]; on the axes it's written out, where atan2 needn't be exact.
fn rc_carg(z: vec2<f32>) -> f32 {
    if (rc_cisnan(z)) { return rc_nan(); }
    if (z.y == 0.0f) { return select(0.0f, rc_pi, z.x < 0.0f); }
    if (z.x == 0.0f) { return select(-rc_half_pi, rc_half_pi, z.y > 0.0f); }
    return atan2(z.y, z.x);
}

fn rc_cmodulus(z: vec2<f32>) -> vec2<f32> { return vec2<f32>(rc_cabs(z), 0.0f); }

fn rc_cln(z: vec2<f32>) -> vec2<f32> {
    if (rc_cisnan(z)) { return rc_cnan(); }
    return vec2<f32>(rc_log(rc_cabs(z)), rc_carg(z));
}

fn rc_cexp(z: vec2<f32>) -> vec2<f32> {
    if (rc_cisnan(z)) { return rc_cnan(); }
    let m = exp(z.x);
    if (z.y == 0.0f) { return vec2<f32>(m, 0.0f); }
    return vec2<f32>(m * cos(z.y), m * sin(z.y));
}

// The principal root, the larger part worked out first so nothing cancels.
fn rc_csqrt(z: vec2<f32>) -> vec2<f32> {
    if (rc_cisnan(z)) { return rc_cnan(); }
    if (z.y == 0.0f) {
        if (z.x >= 0.0f) { return vec2<f32>(sqrt(z.x), 0.0f); }
        return vec2<f32>(0.0f, sqrt(-z.x));
    }
    let half = rc_cabs(z) * 0.5f;
    if (z.x >= 0.0f) {
        let a = sqrt(half + z.x * 0.5f);
        return vec2<f32>(a, z.y / (2.0f * a));
    }
    var b = sqrt(half - z.x * 0.5f);
    if (z.y < 0.0f) { b = -b; }
    return vec2<f32>(z.y / (2.0f * b), b);
}

// A real number's cube root is the real one, as in a real plot; any other, the principal.
fn rc_ccbrt(z: vec2<f32>) -> vec2<f32> {
    if (rc_cisnan(z)) { return rc_cnan(); }
    if (z.y == 0.0f) { return vec2<f32>(rc_cbrt(z.x), 0.0f); }
    return rc_cexp(rc_cln(z) / 3.0f);
}

// z^k by repeated squaring (a negative k divides): at most 31 rounds.
fn rc_cpowi(z: vec2<f32>, k: i32) -> vec2<f32> {
    var base = z;
    var n = abs(k);
    var result = vec2<f32>(1.0f, 0.0f);
    for (var i = 0; i < 31; i++) {
        if (n == 0) { break; }
        if ((n & 1) == 1) { result = rc_cmul(result, base); }
        base = rc_cmul(base, base);
        n = n >> 1u;
    }
    if (k < 0) { return rc_cinv(result); }
    return result;
}

fn rc_cpow(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    if (b.x == 0.0f && b.y == 0.0f) { return vec2<f32>(1.0f, 0.0f); }
    if (rc_cisnan(a) || rc_cisnan(b)) { return rc_cnan(); }
    if (b.y == 0.0f && b.x == floor(b.x) && abs(b.x) <= 64.0f) { return rc_cpowi(a, i32(b.x)); }
    if (a.x == 0.0f && a.y == 0.0f) {
        if (b.x > 0.0f) { return vec2<f32>(0.0f, 0.0f); }
        return rc_cnan();
    }
    if (a.y == 0.0f && a.x > 0.0f && b.y == 0.0f) { return vec2<f32>(rc_pow(a.x, b.x), 0.0f); }
    return rc_cexp(rc_cmul(b, rc_cln(a)));
}

fn rc_csin(z: vec2<f32>) -> vec2<f32> {
    if (z.y == 0.0f) { return vec2<f32>(sin(z.x), 0.0f); }
    return vec2<f32>(sin(z.x) * cosh(z.y), cos(z.x) * sinh(z.y));
}

fn rc_ccos(z: vec2<f32>) -> vec2<f32> {
    if (z.y == 0.0f) { return vec2<f32>(cos(z.x), 0.0f); }
    return vec2<f32>(cos(z.x) * cosh(z.y), -sin(z.x) * sinh(z.y));
}

// Past |im| = 20 it's +-i to every bit of an f32, and cosh would overflow.
fn rc_ctan(z: vec2<f32>) -> vec2<f32> {
    if (rc_cisnan(z)) { return rc_cnan(); }
    if (z.y == 0.0f) { return vec2<f32>(tan(z.x), 0.0f); }
    if (abs(z.y) > 20.0f) { return vec2<f32>(0.0f, sign(z.y)); }
    let d = cos(2.0f * z.x) + cosh(2.0f * z.y);
    return rc_cdiv(vec2<f32>(sin(2.0f * z.x), sinh(2.0f * z.y)), vec2<f32>(d, 0.0f));
}

fn rc_csinh(z: vec2<f32>) -> vec2<f32> {
    if (z.y == 0.0f) { return vec2<f32>(sinh(z.x), 0.0f); }
    return vec2<f32>(sinh(z.x) * cos(z.y), cosh(z.x) * sin(z.y));
}

fn rc_ccosh(z: vec2<f32>) -> vec2<f32> {
    if (z.y == 0.0f) { return vec2<f32>(cosh(z.x), 0.0f); }
    return vec2<f32>(cosh(z.x) * cos(z.y), sinh(z.x) * sin(z.y));
}

// tanh z = -i tan(iz)
fn rc_ctanh(z: vec2<f32>) -> vec2<f32> {
    if (z.y == 0.0f) { return vec2<f32>(tanh(z.x), 0.0f); }
    let w = rc_ctan(vec2<f32>(-z.y, z.x));
    return vec2<f32>(w.y, -w.x);
}

// ln(z + sqrt(z^2 + 1)); odd, so the left half plane goes through the right, where the sum
// doesn't cancel.
fn rc_casinh(z: vec2<f32>) -> vec2<f32> {
    if (z.y == 0.0f) { return vec2<f32>(asinh(z.x), 0.0f); }
    var w = z;
    if (z.x < 0.0f) { w = -z; }
    let r = rc_cln(w + rc_csqrt(rc_cmul(w, w) + vec2<f32>(1.0f, 0.0f)));
    if (z.x < 0.0f) { return -r; }
    return r;
}

// asin z = -i asinh(iz)
fn rc_casin(z: vec2<f32>) -> vec2<f32> {
    if (z.y == 0.0f && abs(z.x) <= 1.0f) { return vec2<f32>(asin(z.x), 0.0f); }
    let w = rc_casinh(vec2<f32>(-z.y, z.x));
    return vec2<f32>(w.y, -w.x);
}

fn rc_cacos(z: vec2<f32>) -> vec2<f32> {
    if (z.y == 0.0f && abs(z.x) <= 1.0f) { return vec2<f32>(acos(z.x), 0.0f); }
    return vec2<f32>(rc_half_pi, 0.0f) - rc_casin(z);
}

// atan z = i/2 (ln(1 - iz) - ln(1 + iz))
fn rc_catan(z: vec2<f32>) -> vec2<f32> {
    if (z.y == 0.0f) { return vec2<f32>(atan(z.x), 0.0f); }
    let d = rc_cln(vec2<f32>(1.0f + z.y, -z.x)) - rc_cln(vec2<f32>(1.0f - z.y, z.x));
    return vec2<f32>(-0.5f * d.y, 0.5f * d.x);
}

fn rc_cacosh(z: vec2<f32>) -> vec2<f32> {
    if (z.y == 0.0f && z.x >= 1.0f) { return vec2<f32>(acosh(z.x), 0.0f); }
    let one = vec2<f32>(1.0f, 0.0f);
    return rc_cln(z + rc_cmul(rc_csqrt(z + one), rc_csqrt(z - one)));
}

fn rc_catanh(z: vec2<f32>) -> vec2<f32> {
    if (z.y == 0.0f && abs(z.x) <= 1.0f) { return vec2<f32>(rc_atanh(z.x), 0.0f); }
    let one = vec2<f32>(1.0f, 0.0f);
    return (rc_cln(one + z) - rc_cln(one - z)) * 0.5f;
}

fn rc_csec(z: vec2<f32>) -> vec2<f32> { return rc_cinv(rc_ccos(z)); }
fn rc_ccsc(z: vec2<f32>) -> vec2<f32> { return rc_cinv(rc_csin(z)); }
fn rc_ccot(z: vec2<f32>) -> vec2<f32> { return rc_cdiv(rc_ccos(z), rc_csin(z)); }
fn rc_casec(z: vec2<f32>) -> vec2<f32> { return rc_cacos(rc_cinv(z)); }
fn rc_cacsc(z: vec2<f32>) -> vec2<f32> { return rc_casin(rc_cinv(z)); }
fn rc_cacot(z: vec2<f32>) -> vec2<f32> { return vec2<f32>(rc_half_pi, 0.0f) - rc_catan(z); }
fn rc_csech(z: vec2<f32>) -> vec2<f32> { return rc_cinv(rc_ccosh(z)); }
fn rc_ccsch(z: vec2<f32>) -> vec2<f32> { return rc_cinv(rc_csinh(z)); }
fn rc_ccoth(z: vec2<f32>) -> vec2<f32> { return rc_cdiv(rc_ccosh(z), rc_csinh(z)); }
fn rc_casech(z: vec2<f32>) -> vec2<f32> { return rc_cacosh(rc_cinv(z)); }
fn rc_cacsch(z: vec2<f32>) -> vec2<f32> { return rc_casinh(rc_cinv(z)); }
fn rc_cacoth(z: vec2<f32>) -> vec2<f32> { return rc_catanh(rc_cinv(z)); }

// floor, ceil, sign, min and max are of real numbers only.
fn rc_cfloor(z: vec2<f32>) -> vec2<f32> {
    if (!rc_creal(z)) { return rc_cnan(); }
    return vec2<f32>(floor(z.x), 0.0f);
}
fn rc_cceil(z: vec2<f32>) -> vec2<f32> {
    if (!rc_creal(z)) { return rc_cnan(); }
    return vec2<f32>(ceil(z.x), 0.0f);
}
fn rc_csign(z: vec2<f32>) -> vec2<f32> {
    if (!rc_creal(z)) { return rc_cnan(); }
    return vec2<f32>(sign(z.x), 0.0f);
}
fn rc_cmin(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    if (!rc_creal(a) || !rc_creal(b)) { return rc_cnan(); }
    return vec2<f32>(min(a.x, b.x), 0.0f);
}
fn rc_cmax(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    if (!rc_creal(a) || !rc_creal(b)) { return rc_cnan(); }
    return vec2<f32>(max(a.x, b.x), 0.0f);
}

