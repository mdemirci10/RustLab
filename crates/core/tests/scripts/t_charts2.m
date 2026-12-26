% Charts, further parts: implicit events, operators with a memory, types, data stores.

% --- implicit events ---
two = ['parallel\noutput y active M.Run\nstate F\n state Off\n end\n state On\n end\n -> Off\n Off -> On [u == 1]\n On -> Off [u == 2]\nend\n' ...
  'state M\n state Idle\n end\n state Run\n end\n -> Idle\n Idle -> Run %s\n Run -> Idle %s\nend\n'];
chk(run(sprintf(two, 'enter(F.On)', 'exit(F.On)'), [0 1 0 2 0]), [0 1 1 0 0]);
chk(run(sprintf(two, 'en(F.On)[u > 0]', 'ex(F.On)'), [0 1 0 2 0]), [0 1 1 0 0]);
chk(run(sprintf(two, 'after(2, enter(F.On))', 'after(3, wakeup)'), [0 1 2 1 0 0 0 0]), [0 0 0 1 1 1 0 0]);
w = ['parallel\noutput n = 0\noutput x = 0\nstate A\n A -> A [x ~= u]{x = u;}\nend\nstate B\n on %s(x): n = n + 1;\nend\n'];
chk(run(sprintf(w, 'change'), [0 1 1 2 2 3]), [0 1 1 2 2 3; 0 1 1 2 2 3]');
chk(run(sprintf(w, 'chg'), [0 0 4]), [0 0 1; 0 0 4]');
m = sprintf('parallel\noutput n = 0\nlocal x = 0\nstate A\n A -> A [x ~= u]{put(u);}\nend\nstate B\n on change(x): n = n + 1;\nend\nmatlab put(v)\n | function put(v)\n | x = v;\n | end\nend\n');
chk(run(m, [0 1 1 2]), [0 1 1 2]);
bad(@() run(sprintf('output x = 0\nstate A\n during: x = x + 1;\n on change(x): x = 0;\nend\n'), [0 0]), 'without end');
bad(@() run(sprintf('output x = 0\nstate A\n on change(u): x = 0;\nend\n'), [0 0]), 'hasChanged(u)');
bad(@() run(sprintf('output x = 0\nstate A\n on enter(Q): x = 0;\nend\n'), [0 0]), 'no state ''Q''');
chk(run(sprintf('output x = 0\nstate A\n on tick: x = x + 1;\nend\n'), [0 0 0]), [0 1 2]);

% --- count, duration and edges ---
c = 'output y = 0\nstate A\n en, du: y = %s;\nend\n'; u = [3 3 1 4 4 4];
chk(run(sprintf(c, 'count(u > 2)'), u), [1 2 0 1 2 3]);
chk(run(sprintf(c, 'duration(u > 2)'), u, 0.5), [0 0.5 0 0 0.5 1]);
chk(run(sprintf(c, 'duration(u > 2, msec)'), u, 0.5), [0 500 0 0 500 1000]);
chk(run(sprintf(c, 'et'), u, 0.1), 0:0.1:0.5);
chk(run(sprintf(c, 'elapsed(sec)'), u, 0.1), 0:0.1:0.5);
% The count starts anew with the state, and goes on where nobody asks for it.
t = 'output y active B\nstate A\nend\nstate B\nend\n-> A\nA -> B [%s]\nB -> A [u == 0]\n';
chk(run(sprintf(t, 'count(u > 2) > 2'), [3 3 3 3 0 3 3 3 3]), [0 0 1 1 0 0 0 1 1]);
chk(run(sprintf(t, 'u < 9 && count(u > 2) >= 3'), [3 9 3 0]), [0 0 1 0]);
chk(run(sprintf(t, 'duration(u > 2) >= 0.2'), [0 3 3 3 3 3], 0.1), [0 0 0 1 1 1]);
e = 'output n = 0\nstate A\n A -> A %s{n = n + 1;}\nend\n'; u = [0 2 0 2 3 1.5 2];
chk(run(sprintf(e, '[rising(u - 1.5)]'), u), [0 1 1 2 2 2 3]);
chk(run(sprintf(e, '[falling(u - 1.5)]'), u), [0 0 1 1 1 2 2]);
chk(run(sprintf(e, '[crossing(u - 1.5)]'), u), [0 1 2 3 3 4 5]);
bad(@() run(sprintf('output y = 0\nstate A\n du: y = f(u);\nend\nfunction z = f(x)\n junction J\n -> J {z = count(x > 1);}\nend\n'), [0 0]), 'not in functions');
% With a variable step the solver stops when the time is up.
new_system('t'); done = onCleanup(@() close_system('t', 0)); set_param('t', 'SaveFormat', 'Array', 'StopTime', '3');
add_block('built-in/Step', 't/s', 'Time', '0.35', 'After', '3'); add_block('built-in/Outport', 't/y');
add_block('built-in/Chart', 't/c', 'Chart', sprintf(['input u\n' t], 'duration(u > 2) >= 1')); add_line('t', {'s/1', 'c/1'}, {'c/1', 'y/1'});
r = sim('t'); chk(r.tout(find(r.yout, 1)), 1.35, 1e-7); clear done

% --- fixed-point numbers ---
f = '%soutput y ''fixdt(1,8,4)'' = 0\noutput z ''ufix4_E1'' = 0\nstate A\n en, du: y = u/3; z = u;\nend\n';
chk(run(sprintf(f, ''), [1 2 3 300 -300]), [5/16 11/16 1 127/16 -8; 2 2 4 30 0]');
chk(run(sprintf(f, sprintf('option C\n')), [1 2 3 300 -300]), [5/16 10/16 1 127/16 -8; 0 2 2 30 0]');
chk(run(sprintf('input u ''fixdt(1,8,2)''\noutput y = 0\nstate A\n en, du: y = 2*u;\nend\n'), [1.25 -3.5]), [2.5 -7]);
bad(@() run(sprintf('input u ''fixdt(1,8,2)''\noutput y = 0\nstate A\n du: y = u;\nend\n'), [1.3 1]), 'does not fit');
bad(@() run(sprintf('output y ''fixdt(8)'' = 0\nstate A\n du: y = u;\nend\n'), [1.3 1]), 'is not valid');

% --- enumerations ---
Simulink.defineIntEnumType('Hue_', {'Red', 'Green', 'Blue'}, [0 5 7], 'DefaultValue', 'Green');
assert(double(Hue_.Blue) == 7 && Hue_(5) == Hue_.Green && Hue_.getDefaultValue == Hue_.Green);
h = '%soutput y ''Enum: Hue_''\nlocal q ''Enum: Hue_'' = Hue_.Red\nstate A\n du: if u > 0\n y = %s;\n end\n if q == %s && u > 1\n q = 7; y = q;\n end\nend\n';
[y, k] = run(sprintf(h, '', 'Hue_.Red', 'Hue_.Red'), [0 0 1 2]); chk(y, [5 5 0 7]); assert(strcmp(k{1}, 'int32'));
chk(run(sprintf(h, sprintf('option C\n'), 'Red', 'Hue_.Red'), [0 0 1 2]), [5 5 0 7]);
chk(run(sprintf('input u ''Enum: Hue_''\noutput y = 0\nstate A\n en, du: y = (u == Hue_.Blue) + 2*(u == Hue_.Red);\nend\n'), [0 5 7]), [2 0 1]);
bad(@() run(sprintf('input u ''Enum: Hue_''\noutput y = 0\nstate A\n du: y = 1;\nend\n'), [0 1]), 'no member with the value 1');
bad(@() run(sprintf('output y ''Enum: Nowhere_''\nstate A\n du: y = 1;\nend\n'), [0 1]), 'no enumeration ''Nowhere_''');
bad(@() Simulink.defineIntEnumType('Hue2_', {'Red', 'Green'}, 1), 'number of values');
% The active state by its name.
a = 'output m childof .\noutput k ''Enum: Deep_'' leafof .\nstate A\n state P\n end\n state Q\n end\n -> P\n P -> Q [u == 1]\nend\nstate B\nend\n-> A\nA -> B [u == 2]\nB -> A [u == 3]\n';
chk(run(sprintf(a), [0 1 2 3]), [1 1 2 1; 1 2 3 1]'); assert(Deep_.Q == 2 && strcmp(char(mModeType(2)), 'B'));
bad(@() run(sprintf('output m childof .\nparallel\nstate A\nend\nstate B\nend\n'), 0), 'parallel states');

% --- structures ---
e1 = Simulink.BusElement; e1.Name = 'p'; e1.Dimensions = 2; e2 = Simulink.BusElement; e2.Name = 'q'; e2.DataType = 'int8';
Pair_ = Simulink.Bus; Pair_.Elements = [e1; e2]; assignin('base', 'Pair_', Pair_);
s = 'output y = 0\nlocal s ''Bus: Pair_''\nlocal r = struct(''a'', 1, ''b'', [1 2 3])\nstate A\n en, du: s.p(2) = u; s.q = 100*u; r.a = r.a + 1; y = s.p(2) + double(s.q) + 1000*r.a + r.b(3);\nend\n';
chk(run(sprintf(s), [1 2]), [2104 3132]);
bad(@() run(sprintf('output y = 0\nlocal s ''Bus: Pair_''\nstate A\n en: s.zz = 1; y = 1;\nend\n'), 0), 'fields of ''s'' must be');
bad(@() run(sprintf('output y = 0\nlocal s ''Bus: Gone_''\nstate A\n en: y = 1;\nend\n'), 0), 'no bus object ''Gone_''');
new_system('t'); done = onCleanup(@() close_system('t', 0)); set_param('t', 'SaveFormat', 'Array', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '2');
add_block('built-in/Clock', 't/u'); add_block('built-in/Constant', 't/k', 'Value', '7'); add_block('built-in/BusCreator', 't/b'); add_block('built-in/BusSelector', 't/s', 'OutputSignals', 'q,p'); add_block('built-in/Outport', 't/y'); add_block('built-in/Outport', 't/z');
add_block('built-in/Chart', 't/c', 'Chart', sprintf('input v\noutput o ''Bus: Pair_''\nstate A\n en, du: o.p = [v.t; v.c]; o.q = 10*v.t;\nend\n'));
h1 = add_line('t', 'u/1', 'b/1'); set_param(h1, 'Name', 't'); h2 = add_line('t', 'k/1', 'b/2'); set_param(h2, 'Name', 'c');
add_line('t', {'b/1', 'c/1', 's/1', 's/2'}, {'c/1', 's/1', 'y/1', 'z/1'});
r = sim('t'); chk(r.yout, [0 0 7; 10 1 7; 20 2 7]); clear done

% --- data stores ---
new_system('t'); done = onCleanup(@() close_system('t', 0)); set_param('t', 'SaveFormat', 'Array', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '3');
add_block('built-in/DataStoreMemory', 't/m', 'DataStoreName', 'A', 'InitialValue', 'int8([5 6])'); add_block('built-in/DataStoreRead', 't/r', 'DataStoreName', 'A'); add_block('built-in/Outport', 't/y'); add_line('t', 'r/1', 'y/1');
add_block('built-in/Chart', 't/c', 'Chart', sprintf('store A\noutput q = 0\nstate S\n en: q = A(2);\n du: A(1) = A(1) + 1; A(2) = 300; q = A(1);\nend\n')); add_block('built-in/Outport', 't/q'); add_line('t', 'c/1', 'q/1');
r = sim('t'); chk(r.yout(:, 3), [6 6 7 8]); chk(r.yout(end, 2), 127); chk(diff(r.yout(2:4, 1)), [1 1]);
set_param('t/c', 'Chart', sprintf('store B\noutput q = 0\nstate S\n en: q = B;\nend\n')); bad(@() sim('t'), 'No Data Store Memory block named ''B''');
clear done

% --- all of it in files ---
all = sprintf(['input u\noutput y ''fixdt(1,8,4)'' = 0\noutput h ''Enum: Hue_'' = Hue_.Blue\noutput m childof .\noutput k ''Enum: Deep_'' leafof A\noutput o ''Bus: Pair_''\nstore A\n' ...
  'state A\n en, du: y = u/3; o.q = 5*u; A(1) = A(1) + 1;\n on enter(A.Q): h = Hue_.Red;\n state P\n end\n state Q\n end\n -> P\n P -> Q [rising(u - 1.5) || count(u > 0) > 4]\nend\nstate B\nend\n-> A\nA -> B [duration(u > 2) >= 2]\n']);
new_system('tf'); done = onCleanup(@() close_system('tf', 0)); set_param('tf', 'SaveFormat', 'Array', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '5');
add_block('built-in/DataStoreMemory', 'tf/m', 'DataStoreName', 'A', 'InitialValue', '[5 6]'); add_block('built-in/Clock', 'tf/u'); add_block('built-in/Chart', 'tf/c', 'Chart', all); add_line('tf', 'u/1', 'c/1');
for k = 1:5, add_block('built-in/Outport', sprintf('tf/y%d', k)); add_line('tf', sprintf('c/%d', k), sprintf('y%d/1', k)); end
r = sim('tf'); chk(r.yout(:, 2:4), [7 1 1; 7 1 1; 0 1 2; 0 1 2; 0 1 2; 0 2 0]);
d = tempname; mkdir(d); text = '';
for x = {'tf.slx', 'tf.mdl', 'tf.slx'}
  x = fullfile(d, x{1}); save_system('tf', x); close_system('tf'); load_system(x); q = sim('tf'); chk(q.yout, r.yout);
  now = get_param('tf/c', 'Chart'); if ~isempty(text), assert(strcmp(now, text)); end, text = now;
end
clear done
% Generated code does not know them yet and says so.
g = {'on enter(A): y = 1;', 'enter'; 'du: y = count(u > 1);', 'count'; 'on rising(u): y = 1;', 'rising'; 'du: w = 1;', 'fixed-point'; 'on tick: y = 1;', 'tick'};
for k = 1:size(g, 1)
  new_system('tg'); done = onCleanup(@() close_system('tg', 0)); set_param('tg', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1'); more = ''; if k == 4, more = sprintf('local w ''fixdt(1,8,4)''\n'); end
  add_block('built-in/Constant', 'tg/u'); add_block('built-in/Chart', 'tg/c', 'Chart', sprintf('input u\noutput y = 0\n%sstate A\n %s\nend\n', more, g{k, 1})); add_block('built-in/Outport', 'tg/y'); add_line('tg', {'u/1', 'c/1'}, {'c/1', 'y/1'});
  bad(@() evalc('slbuild(''tg'', ''GenerateCodeOnly'', true);'), g{k, 2}); clear done
end
function [y, c] = run(chart, u, h, bars)
if nargin < 3, h = 1; end
if ~contains(chart, 'input u'), chart = ['input u' newline chart]; end
% Options come first in the text, wherever they were put.
assignin('base', 'uu_', [(0:numel(u) - 1)'*h, u(:)]); evalin('base', 'k0 = 4;');
new_system('t'); done = onCleanup(@() close_system('t', 0));
set_param('t', 'SaveFormat', 'Array', 'Solver', 'FixedStepDiscrete', 'FixedStep', num2str(h), 'StopTime', num2str((numel(u) - 1)*h, 17));
add_block('built-in/FromWorkspace', 't/u', 'VariableName', 'uu_'); add_block('built-in/Chart', 't/c', 'Chart', chart); add_line('t', 'u/1', 'c/1');
n = get_param('t/c', 'Ports'); c = {};
for k = 1:n(2), add_block('built-in/Outport', sprintf('t/y%d', k)); add_line('t', sprintf('c/%d', k), sprintf('y%d/1', k)); end
if nargin > 3
  add_block('simulink/User-Defined Functions/MATLAB Function', 't/z', 'Script', sprintf('function z = f(u)\ndisp(''|''); z = u;\nend'), 'SampleTime', num2str(h)); add_block('built-in/Terminator', 't/e'); add_line('t', {'c/1', 'z/1'}, {'z/1', 'e/1'});
end
r = sim('t'); y = [];
if n(2) > 0, y = r.yout; end
if nargout > 1, set_param('t', 'SaveFormat', 'Dataset'); r = sim('t'); c = arrayfun(@(k) class(r.yout{k}.Values.Data), 1:n(2), 'UniformOutput', false); end
end
function is(a, b)
if ~isequal(a(:), b(:)), error('order:\n  %s\nwanted:\n  %s', strjoin(a, ', '), strjoin(b, ', ')); end
end
function bad(f, w)
try
  f();
catch e
  assert(contains(e.message, w), '%s', e.message); return
end
error('no error where %s was expected', w);
end
function chk(a, b, tol)
if nargin < 3, tol = 1e-9; end
assert(numel(a) == numel(b), 'sizes %d %d', numel(a), numel(b));
if ~isequal(size(a), size(b)), a = a(:); b = b(:); end
assert(max(abs(double(a(:)) - double(b(:)))) <= tol, 'got %s', mat2str(double(a), 8));
end
