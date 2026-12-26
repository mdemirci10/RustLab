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
  `/usr/share/rustlab/examples`.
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
- **About 1500 functions**: linear algebra, statistics, polynomials, interpolation, FFT and
  filtering, integration, root finding, optimisation, ODEs, text and regular expressions, JSON
- **Files**: text files, CSV, MAT-files of versions 5 to 7.3, HDF5, and pictures (PNG, JPEG,
  GIF, BMP, TIFF)
- **Plots**: lines, scatter, bars, histograms, areas, pies, error bars, contours, surfaces,
  meshes, images, quiver, polar, log axes, subplots, legends, colour maps; saved as PNG or SVG
- **Figures** can be zoomed, and two cursors show the values of all lines, their differences,
  and the least, greatest, mean and RMS value between them
- **Windows of your own**: `uicontrol`, `uifigure` and its components, menus, tabs, grid
  layouts, dialogs, timers, and apps written as `matlab.apps.AppBase` classes; see
  [interface.m](examples/interface.m)
- **Toolbox functions**: control systems (`tf`, `ss`, `bode`, `margin`, `lqr`, `pidtune`),
  signal processing (filter design, spectra, resampling), statistics (distributions, tests,
  regression, clustering), optimization (`linprog`, `quadprog`, `fmincon`, `lsqnonlin`, `ga`),
  curve fitting, stiff and boundary value problems, image processing, and digital modulation
  (`qammod`, `pskmod`, `awgn`, `biterr`); see [toolboxes.m](examples/toolboxes.m)
- **Symbolic math**: `syms`, `solve`, `diff`, `int`, `limit`, `taylor`, `dsolve`, `laplace`,
  `fourier`, `ztrans`, `simplify`, `factor`, matrices, `vpa`, `latex` and `matlabFunction`; see
  [symbolic.m](examples/symbolic.m)
- **Functions in C and C++**: `mex` compiles them with the compiler of your computer; see
  [mex_function.m](examples/mex_function.m)

`help` lists every function. The [examples](examples) folder has programs to try.

### Block diagrams

RustLab can build and simulate block diagrams in the style of Simulink. **Simulink** on
the HOME tab, or the same picture at the top right of any tab, starts a new diagram, opens a
saved one or shows an example. Opening a `.slx` or `.mdl` file, such as
`examples/heating.slx`, from the file list works too.

- **Editor**: drag blocks from the library or double-click the canvas and type a name;
  pull lines from port to port, bend and branch them, name and log signals; notes, colours,
  rotation, commenting out; undo, copy and paste, subsystems, automatic arrangement, a model
  explorer, and scopes and displays that follow a running simulation
- **About 260 signal blocks**: sources, sinks, continuous and discrete systems, PID, maths,
  matrices, logic, lookup tables, buses, data types with fixed-point numbers (`fixdt`), signal
  routing, MATLAB functions, System objects, S-functions in MATLAB, C and C++, and subsystems
  that are enabled, triggered, called or iterated; and from the add-on libraries, blocks for
  control systems, signal processing, communications and flip-flops
- **Physical networks** in the style of Simscape: about 80 electrical, mechanical, thermal and
  hydraulic parts with units, connected by lines without a direction and solved together with
  the signals; see [motor_speed.mdl](examples/motor_speed.mdl)
- **State charts** in the style of Stateflow: nested and parallel states, history, junctions,
  events, timing (`after`, `every`, `temporalCount`), flow-chart and MATLAB functions, truth
  tables and subcharts, in an editor of their own that shows the active states; see
  [crossing.mdl](examples/crossing.mdl)
- **C code**: `rtwbuild`, `slbuild` or the **C Code** button turn a model with a fixed step
  (`ode1` to `ode5` or discrete) into readable C99 with a Makefile, and `codegen` does so for a function; see
  [code_generation.m](examples/code_generation.m) and, for blocks written in C,
  [s_function.m](examples/s_function.m)
- **Reuse**: masks, libraries of your own with linked blocks, and model references
- **Simulation**: variable-step (`ode45`, `ode23`, `ode113`, `ode15s`, `ode23s`, `ode23t`,
  `ode23tb`), fixed-step (`ode1` to `ode5`, `ode8`, `ode14x`) and discrete solvers, several
  sample rates, zero-crossing detection and algebraic loops; pause, step and continue
- **From programs**: `new_system`, `add_block`, `add_line`, `set_param`, `get_param`,
  `find_system`, `sim`, `Simulink.SimulationInput`, `linmod`, `trim`, `open_system`,
  `save_system` and others, with the usual block and parameter names; see
  [models.m](examples/models.m)

Its limits:

- `.slx` files are written from public knowledge of the format and have **not** been tried in
  Simulink itself. Blocks RustLab does not know stay in the model as placeholders, with a
  warning, and are kept when saving. The same holds for charts, physical parts and the add-on
  blocks: their form in files comes from public knowledge and is not tested with real files.
- Fixed-point arithmetic without an output type of its own is done in double precision, and
  logged values are plain numbers, not `fi` objects.
- Charts have no state transition tables, atomic subcharts, `enter`, `exit` and `change`
  events, `count`, `duration`, edge operators, enumerated data or access from programs
  through `Stateflow` objects.
- Physical networks have only basic parts, with single values as physical signals: no
  semiconductors beyond the diode, and no gas, magnetic, multibody or three-phase parts. There
  is no start from steady state and no local solver, and the lines cannot be bent by hand. Stiff
  circuits need `ode15s`, `ode23t` or `ode23s`.
- Of the add-on libraries only the most used blocks exist. Aerospace, vehicle, radar, vision and
  other blocksets are missing.
- C code cannot be made from models with other solvers, physical networks, S-functions, System
  objects, algebraic loops, and blocks that change the sample rate, such as Downsample or
  Buffer; nor from functions with cell arrays, `try` or arrays that grow. An error names what
  stands in the way. The code was tried with clang on a Mac, not on embedded targets.
- Scopes have no triggers. Accelerator and external modes and model workspaces are missing.

## What does not work yet

- **Toolboxes**: only the most used functions of the areas above. Among the missing ones are
  - control: `connect`, `hinfsyn`, `h2syn`, `lqg`, `frd`, system identification
  - signals: `designfilt`, `stft`, `pspectrum`, wavelets
  - images: `watershed`, `imwarp` and registration, `adapthisteq`, `radon`, `imfindcircles`
  - statistics: machine learning, `fitglm`, `fitnlm`, `anovan`, `multcompare`
  - optimization: problems written with `optimvar`, `gamultiobj`, `GlobalSearch`, `dde23`
  - communications: channel coding, OFDM, synchronization and channel models
  - and all other toolboxes, such as deep learning
- **Symbolic math**: inequalities, `ReturnConditions`, Airy and Bessel type equations, and some
  definite integrals and sums, which stay unevaluated. Of assumptions such as `x > 5` only the
  sign is kept. Symbolic values cannot be saved in MAT-files.
- **Apps**: files of App Designer (`.mlapp`) cannot be opened; an app exported as a `.m`
  file runs if it keeps to the supported components. Controls do not appear in saved pictures.
- **MEX**: files compiled for MATLAB cannot be loaded, so the C or C++ source is needed. The C++
  `mex.hpp` interface, Fortran, and MATLAB's BLAS and LAPACK libraries are missing.
- **Files**: Excel sheets, version 4 MAT-files, and objects or function handles in MAT-files
- The limits of block diagrams listed above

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
