//! Functions of the symbolic toolbox; the work is done in `crate::sym`.
use super::*;

pub fn register(t: &mut Table) {
    macro_rules! symbolic {
        ($($n:literal),+ $(,)?) => { $( def!(t, $n, 0, 999, |it, a, n| crate::sym::call(it, $n, a, n)); )+ };
    }
    symbolic!(
        "syms", "sym", "str2sym", "symfun", "formula", "argnames", "vpa", "digits", "matlabFunction", "latex", "pretty", "ccode",
        "int", "limit", "taylor", "hessian", "laplacian", "jacobian", "divergence", "curl", "laplace", "ilaplace", "fourier", "ifourier",
        "ztrans", "iztrans", "symsum", "symprod", "solve", "vpasolve", "dsolve", "isAlways", "assume", "assumeAlso", "assumptions", "in",
        "simplify", "expand", "simplifyFraction", "combine", "rewrite", "collect", "horner", "subs", "numden", "partfrac", "coeffs", "sym2poly",
        "poly2sym", "polynomialDegree", "symvar", "children", "lhs", "rhs", "has", "piecewise", "finverse", "resultant", "charpoly", "adjoint", "root",
        "heaviside", "dirac", "sinint", "cosint", "ei", "logint", "fresnels", "fresnelc", "lambertw", "zeta", "erfi", "kroneckerDelta", "symtrue", "symfalse",
    );
}
