# RustLab

An experimental, free and open-source MATLAB-compatible environment, built in Rust.

RustLab runs programs written in the MATLAB language. It has its own interpreter,
numerics and plotting, and comes in two forms:

- **`rustlab-gui`**: a desktop window with an editor, command window, workspace,
  file browser and figure windows
- **`rustlab`**: the same language in a terminal, for scripts and one-liners

## Download

[Releases](https://github.com/mdemirci10/RustLab/releases) has ready-made programs, with
the terminal version and the examples.

- **Mac with Apple silicon** (M1 or newer, macOS 11 or later): unzip and move `RustLab.app` to
  Applications. The program is not notarised by Apple, so macOS blocks it the first time. Try
  to open it once, then choose **Open Anyway** under System Settings > Privacy & Security.
- **Pardus** (23 or 25, 64-bit): open the file ending in `_pardus_amd64.deb` with the package
  installer, or run `sudo apt install ./rustlab_*_pardus_amd64.deb`. RustLab then appears in the
  applications menu, the terminal version is `rustlab`, and the examples are in
  `/usr/share/doc/rustlab/examples`.
- **Ubuntu** (22.04 or later, 64-bit): the same with the file ending in `_ubuntu_amd64.deb`:
  `sudo apt install ./rustlab_*_ubuntu_amd64.deb`.
- **Windows** (64-bit, Windows 10 or later): unzip the whole folder and open `RustLab.exe`. The
  program is not signed, so SmartScreen may stop it the first time: choose **More info**,
  then **Run anyway**. The terminal version is `rustlab-cli.exe`.

## Building from source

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
  `global` and `persistent`, command syntax, implicit expansion, `eval`, nested functions,
  `arguments` blocks, packages, and `classdef` classes with inheritance, handle classes,
  events, enumerations and operator overloading
- **Types**: double, single, all integer classes, logical, char, string, complex, N-D arrays,
  cell arrays, struct arrays, function handles, `containers.Map`, `table` and `timetable`,
  `datetime`, `duration` and `calendarDuration`, `categorical`, sparse matrices
- **About 700 functions**: linear algebra, statistics, polynomials, interpolation, FFT and
  filtering, integration, root finding, optimisation, ODEs, text and regular expressions, JSON
- **Files**: text files, CSV, MAT-files of versions 5 to 7.3, HDF5, and pictures (PNG, JPEG,
  GIF, BMP, TIFF)
- **Plots**: lines, scatter, bars, histograms, areas, pies, error bars, contours, surfaces,
  meshes, images, quiver, polar, log axes, subplots, legends, colour maps; saved as PNG or SVG
- **Windows of your own**: `uicontrol`, `uifigure` and its components, menus, tabs, grid
  layouts, dialogs, timers, and apps written as `matlab.apps.AppBase` classes; see
  [interface.m](examples/interface.m)
- **Functions in C and C++**: `mex` compiles them with the compiler of your computer; see
  [mex_function.m](examples/mex_function.m)

`help` lists every function. The [examples](examples) folder has programs to try.

### Block diagrams

RustLab can build and simulate block diagrams in the style of Simulink. **Simulink** on
the HOME tab, or the same picture at the top right of any tab, starts a new diagram, opens a
saved one or shows an example. Opening an `.mdl` file, such as
`examples/bouncing_ball.mdl`, from the file list works too.

- **Editor**: drag blocks from the library or double-click the canvas and type a name;
  pull lines from port to port, or from a line to branch it; double-click a block for its
  settings; undo, copy and paste, subsystems, and automatic arrangement
- **About 70 blocks**: sources, sinks, continuous and discrete systems, PID, maths, logic,
  lookup tables, limits and friction, switches, Goto/From, MATLAB functions, and
  subsystems that can be enabled or triggered
- **Simulation**: variable-step (`ode45`, `ode23`, `ode23s`) and fixed-step (`ode1` to
  `ode4`) solvers, several sample rates, zero-crossing detection and algebraic loops
- **From programs**: `new_system`, `add_block`, `add_line`, `set_param`, `get_param`,
  `find_system`, `sim`, `linmod`, `open_system`, `save_system` and others, with the
  usual block and parameter names; see [models.m](examples/models.m)

Its limits:

- Models are read and written as text `.mdl` files. The newer `.slx` format is not
  supported, and blocks RustLab does not know are skipped with a warning.
- Signals are real vectors: no matrices, buses, complex values or integer types.
- `ode15s`, `ode23t` and `ode23tb` run as `ode23s`. Files that ask for `ode5`, `ode8` or
  `ode113` run with `ode4` or `ode45`, with a warning.
- Scopes show the finished run, not a live picture. Lines are routed automatically and
  cannot be bent by hand.
- State machines (Stateflow), physical modelling (Simscape), code generation, masks,
  libraries of your own, model references, S-functions and the add-on blocksets are missing.

## What does not work yet

- `classdef` classes, nested functions and `arguments` blocks
- `table`, `datetime`, `categorical` and sparse matrices
- Toolboxes, symbolic math, MEX files, apps and `uicontrol` interfaces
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
`crates/core/src/builtins/lib`, which is the easiest place to add one.

`scripts` holds a program for each system that builds its package. The one for Macs runs by
hand; a workflow tests and builds the others when a version tag is pushed.

Run the tests with:

```bash
cargo test --workspace
```

## Licence

MIT. RustLab is an independent project, not affiliated with or endorsed by
The MathWorks, Inc. MATLAB and Simulink are registered trademarks of The MathWorks, Inc.
