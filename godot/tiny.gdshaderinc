// The least a number divided by, or taken the logarithm of, may be: max(x, TINY). It's 1e-30, given by its bits, because
// Godot writes a shader's constants out with 14 decimals: a 1.0e-30 in the source is 0 by the time it's compiled, and
// max(x, 1.0e-30) guards nothing (docs/pitfalls.md; the engine's util.rs has a test that no shader has one). A define,
// not a const: a const can't be made from bits.
#define TINY uintBitsToFloat(0x0DA24260u)
