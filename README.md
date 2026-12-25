# RustLab

An experimental, free and open-source MATLAB-compatible environment, built in Rust.

RustLab runs programs written in the MATLAB language. It has its own interpreter,
numerics and plotting, and comes in two forms:

- **`rustlab-gui`**: a desktop window with an editor, command window, workspace,
  file browser and figure windows
- **`rustlab`**: the same language in a terminal, for scripts and one-liners

## Getting started

You need a recent [Rust toolchain](https://rustup.rs) (1.95 or newer).

```bash
cargo run --release -p rustlab-gui
```

```bash
cargo run --release -p rustlab
```

```bash
cargo run --release -p rustlab -- examples/basics.m
```

Other terminal options:

```bash
rustlab -e "disp(inv([2 1; 1 3]))"
rustlab --figures out examples/plots.m
```

The second command saves every figure as `out/figure_N.svg`.

## What works

- **Language**: scripts, functions and function files, anonymous functions and handles,
  `if`/`for`/`while`/`switch`/`try`, `varargin`/`varargout`, `nargin`/`nargout`,
  `global` and `persistent`, command syntax, implicit expansion, `eval`
- **Types**: double, single, all integer classes, logical, char, string, complex, N-D arrays,
  cell arrays, struct arrays, function handles, `containers.Map`
- **About 700 functions**: linear algebra, statistics, polynomials, interpolation, FFT and
  filtering, integration, root finding, optimisation, ODEs, text and regular expressions, JSON
- **Files**: text files, CSV, and MAT-files up to version 7
- **Plots**: lines, scatter, bars, histograms, areas, pies, error bars, contours, surfaces,
  meshes, images, quiver, polar, log axes, subplots, legends, colour maps; saved as PNG or SVG

`help` lists every function. The [examples](examples) folder has programs to try.

## What does not work yet

- `classdef` classes, nested functions and `arguments` blocks
- `table`, `datetime`, `categorical` and sparse matrices
- Simulink, toolboxes, symbolic math, MEX files, apps and `uicontrol` interfaces
- Reading and writing pictures (`imread`, `imwrite`), and version 7.3 MAT-files
- Singular vectors and QR of complex matrices (complex singular values do work)

Known differences:

- `int64` and `uint64` are exact only up to 2^53.
- `rand` follows MATLAB's default generator; `randn` gives a different sequence.
- Eigenvalues may come in a different order, and eigenvectors with a different sign.

The results are checked against known mathematical answers and documented behaviour.
They have **not** been compared side by side with a MATLAB installation, so please
check anything important and report differences.

## Layout

| Path | Contents |
| --- | --- |
| `crates/core` | Language, functions and figure drawing; no user interface |
| `crates/cli` | The `rustlab` command |
| `crates/gui` | The `rustlab-gui` desktop program |

Functions written in the MATLAB language itself are in
`crates/core/src/builtins/lib.m`, which is the easiest place to add one.

Run the tests with:

```bash
cargo test --workspace
```

## Licence

MIT. RustLab is an independent project, not affiliated with or endorsed by
The MathWorks, Inc. MATLAB is a registered trademark of The MathWorks, Inc.
