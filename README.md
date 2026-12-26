# RustLab

Free and open-source software for designing and simulating satellite systems, built in Rust.

RustLab is an experimental, MATLAB-compatible environment. Orbits, attitude control and other
satellite subsystems are described as programs in the MATLAB language or as block diagrams, then
simulated and plotted. It has its own interpreter, numerics and plotting, and comes in two forms:

- **`rustlab-gui`**: a desktop window with an editor, command window, workspace,
  file browser and figure windows
- **`rustlab`**: the same language in a terminal, for scripts and one-liners

## Satellite systems

What RustLab offers for each part of the work:

| Work | In RustLab |
| --- | --- |
| Orbits | Equations of motion with perturbations, solved with `ode45`, `ode113` and other solvers; 3-D plots |
| Environment and coordinates | Gravity, atmosphere, rotations and quaternions, as functions and blocks; an orbit propagator block |
| Attitude control | `ss`, `lqr`, `place`, `pidtune`, `bode` and `margin`, and closed loops as block diagrams |
| Operating modes | State charts, such as detumbling, pointing and safe mode |
| Sensors and telemetry | Filter design, spectra, statistics and curve fitting; CSV, MAT and HDF5 files |
| Existing C and C++ code | Called from programs through `mex` |
| Code from a model | C99 or safe Rust, from models with a fixed step |

An orbit whose plane follows the Sun, which turns about 0.986 degrees a day:

```matlab
% One day of a 550 km sun-synchronous orbit, with the flattening of the Earth (J2)
mu = 398600.4418; Re = 6378.137; J2 = 1.08263e-3;    % km, s
a = Re + 550; inc = deg2rad(97.6);
r0 = [a; 0; 0]; v0 = sqrt(mu/a) * [0; cos(inc); sin(inc)];
acc = @(r) -mu*r/norm(r)^3 - 1.5*J2*mu*Re^2/norm(r)^5 * (r .* ([1; 1; 3] - 5*r(3)^2/norm(r)^2));
[t, x] = ode45(@(t, x) [x(4:6); acc(x(1:3))], [0 86400], [r0; v0], odeset('RelTol', 1e-9, 'AbsTol', 1e-9));
h = cross(x(:, 1:3), x(:, 4:6));                     % normal of the orbit plane
node = unwrap(atan2(h(:, 1), -h(:, 2)));
fprintf('The orbit plane turns %.3f degrees a day\n', rad2deg(node(end) - node(1)));
plot3(x(:, 1), x(:, 2), x(:, 3)), axis equal, grid on
```

Pointing a satellite with a reaction wheel:

```matlab
% Pointing one axis of a small satellite with a reaction wheel
J = 0.05;                                            % kg m^2
A = [0 1; 0 0]; B = [0; 1/J];
K = lqr(A, B, diag([1 10]), 1e4);                    % angle and rate feedback
pointing = ss(A - B*K, B*K(1), [1 0], 0);
step(deg2rad(30) * pointing)
info = stepinfo(pointing);
fprintf('Settles in %.0f s\n', info.SettlingTime);
```

Save either one as a `.m` file and run it in the editor or with `rustlab file.m`.

Not in this version: blocks for star trackers, reaction wheels, magnetorquers and other
satellite equipment; and code from models that contain aerospace blocks. Generated C and Rust
code has been run on desktop computers only, not on RTEMS, FreeRTOS or flight hardware.
RustLab is for design and study, and its results have not been validated for flight.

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
- **About 2000 functions**: linear algebra, statistics, polynomials, interpolation, FFT and
  filtering, integration, root finding, optimisation, ODEs, text and regular expressions, JSON
- **Files**: text files, CSV, Excel workbooks (`.xlsx`), MAT-files of versions 4 to 7.3 with
  objects, tables, strings and function handles, HDF5, and pictures (PNG, JPEG, GIF, BMP, TIFF)
- **Plots**: lines, scatter, bars, histograms, areas, pies, error bars, contours, surfaces,
  meshes, images, quiver, polar, log axes, subplots, legends, colour maps; saved as PNG or SVG
- **Figures** can be zoomed, and two cursors show the values of all lines, their differences,
  and the least, greatest, mean and RMS value between them
- **Windows of your own**: `uicontrol`, `uifigure` and its components, menus, tabs, grid
  layouts, dialogs, timers, and apps: `matlab.apps.AppBase` classes and `.mlapp` files of App
  Designer; see [interface.m](examples/interface.m)
- **Toolbox functions**; see [toolboxes.m](examples/toolboxes.m)
  - control systems (`tf`, `ss`, `bode`, `margin`, `lqr`, `pidtune`, `connect`, `hinfsyn`, `lqg`)
    and system identification (`arx`, `tfest`, `n4sid`)
  - signal processing: filter design (`designfilt`), spectra, `stft`, wavelets, resampling
  - statistics and learning: distributions, tests, regression (`fitlm`, `fitglm`, `fitnlm`),
    clustering, trees, ensembles, support vector machines, nearest neighbours, Gaussian processes
  - optimization: `linprog`, `quadprog`, `fmincon`, `lsqnonlin`, `ga`, `gamultiobj`,
    `GlobalSearch`, problems written with `optimvar`, and curve fitting
  - differential equations: stiff, boundary value and delay problems
  - communications: modulation, channel coding (convolutional, Reed-Solomon, BCH), OFDM,
    synchronization and fading channels
  - neural networks: `trainNetwork`, `trainnet`, `dlarray` with automatic gradients, dense,
    convolution and LSTM layers, `feedforwardnet`; on the CPU only
  - images and computer vision: filters, segmentation, registration, features and matching,
    optical flow, tracking; see [vision.m](examples/vision.m)
  - aerospace: atmosphere, gravity, coordinates, rotations, orbits; see
    [aircraft.m](examples/aircraft.m)
  - radar and phased arrays: waveforms, arrays, detection (CFAR), direction finding, and Kalman
    and multi-object trackers; see [radar.m](examples/radar.m)
- **Symbolic math**: `syms`, `solve` with inequalities and conditions, `diff`, `int`, `limit`, `taylor`, `dsolve`, `laplace`,
  `fourier`, `ztrans`, `simplify`, `factor`, matrices, `vpa`, `latex` and `matlabFunction`; see
  [symbolic.m](examples/symbolic.m)
- **Functions in C and C++**: `mex` compiles them with the compiler of your computer, with the
  C interface or the one of `mex.hpp`; see [mex_function.m](examples/mex_function.m)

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
- **About 400 signal blocks**: sources, sinks, continuous and discrete systems, PID, maths,
  matrices, logic, lookup tables, buses, data types with fixed-point numbers (`fixdt`), signal
  routing, MATLAB functions, System objects, S-functions in MATLAB, C and C++, and subsystems
  that are enabled, triggered, called or iterated; and from the add-on libraries, blocks for
  control systems, signal processing, communications, computer vision, aerospace, radar and
  flip-flops
- **Physical networks** in the style of Simscape: about 200 electrical, semiconductor,
  three-phase, magnetic, mechanical, driveline, multibody, thermal, hydraulic, gas and liquid
  parts with units, connected by lines without a direction and solved together with the signals,
  also with a fixed-step solver of their own or from steady state; see
  [motor_speed.mdl](examples/motor_speed.mdl) and [bodies.m](examples/bodies.m)
- **State charts** in the style of Stateflow: nested and parallel states, history, junctions,
  events, timing (`after`, `every`, `count`, `duration`), flow-chart, MATLAB and Simulink
  functions, atomic subcharts, truth tables and state transition tables, in an editor of their
  own that shows the active states and stops at breakpoints; programs reach their parts through
  `sfroot` and `Stateflow` objects; see
  [crossing.mdl](examples/crossing.mdl)
- **C and Rust code**: `rtwbuild`, `slbuild` or the button for code turn a model with a fixed
  step (`ode1` to `ode5` or discrete) into readable C99 with a Makefile, or with `TargetLang`
  set to `Rust` into safe Rust with a Cargo project. `codegen` does so for a function, with
  `-lang:rust` for Rust; see [code_generation.m](examples/code_generation.m) and, for blocks
  written in C, [s_function.m](examples/s_function.m)
- **Simulation modes**: normal; accelerator and rapid accelerator, which compile the model; and
  external, in which the generated C program runs on its own, sends its signals and takes changed
  parameters
- **Reuse**: masks, model workspaces, libraries of your own with linked blocks, and model
  references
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
- Charts cannot hold arrays of enumerated or bus data, states cannot hold a diagram that runs,
  and breakpoints are not saved with the model.
- Physical networks: friction in clutches and brakes is smoothed, so they creep a little instead
  of locking. Moist air, two-phase fluids, contact, joint limits, joints that follow a given
  motion and a 3-D view of bodies are missing. Networks cannot be in triggered, called or iterated
  subsystems. Stiff circuits need `ode15s`, `ode23t` or `ode23s`, or the local solver.
- Of the add-on libraries only the most used blocks exist. Vehicle, robotics and other blocksets
  are missing. Aerospace blocks use metric units, and aerospace, radar and most vision blocks in
  models made elsewhere are not all recognised.
- Code cannot be made from models with variable-step solvers, physical networks, vision, aerospace
  and radar blocks, S-functions in the MATLAB language, or some features of charts, such as
  `count`, edges and enumerated data; nor from functions with `try`, `rand` or arrays that grow.
  C S-functions need C as the target. An error names what stands in the way; the accelerator then
  simulates in normal mode. The code was tried on a Mac, not on embedded targets.
- External mode works with C programs. Its connection has no password or encryption; it is
  open to the same computer only unless `ExtModeHost` says otherwise.

## What does not work yet

- **Toolboxes**: only the most used functions of the areas above. Among the missing ones are
  LDPC and turbo codes, networks with branches, `gru` layers and GPUs, and whole toolboxes such as
  robotics, automated driving, text analytics, finance and databases.
- **Symbolic math**: inequalities in several unknowns, conditions of integrals, and some
  definite integrals, sums and differential equations, which stay unevaluated. Assumptions can
  tie one variable to numbers, not several variables to each other.
- **Apps**: apps can only be opened and changed as programs; there is no designer to draw them.
- **MEX**: files compiled for MATLAB cannot be loaded, so the C or C++ source is needed. Fortran and
  MATLAB's BLAS and LAPACK libraries are missing, and `mex.hpp` has no asynchronous calls.
- **Files**: old Excel files (`.xls`), and objects in MAT-files whose class RustLab does not know
- **Time zones** by name, such as `Europe/Istanbul`, on Windows; offsets such as `+03:00` work
- The limits of block diagrams listed above

Objects in MAT-files, Excel files, `.mlapp` and `.slx` files follow public descriptions of the
formats. They were tested with files RustLab or its tests wrote, not with the original programs.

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
