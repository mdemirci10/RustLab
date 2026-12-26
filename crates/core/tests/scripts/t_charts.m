% State charts: the order of actions follows the documented semantics of Stateflow.
d = tempname; mkdir(d);

% --- entering, leaving, during, and transitions across levels ---
base = ['state A\n entry: disp(''en A'');\n during: disp(''du A'');\n exit: disp(''ex A'');\n' ...
  ' state A1\n  en: disp(''en A1''); du: disp(''du A1''); ex: disp(''ex A1'');\n end\n' ...
  ' state A2\n  en, du: disp(''A2'');\n  ex: disp(''ex A2'');\n end\n -> A1\n%s\nend\n' ...
  'state B\n entry: disp(''en B'');\n exit: disp(''ex B'');\n state B1\n  entry: disp(''en B1'');\n exit: disp(''ex B1'');\n end\n -> B1 {disp(''dc'')}/disp(''dt'')\nend\n-> A\n%s\n'];
is(order(sprintf(base, '', 'A.A1 -> B.B1 [u == 1]{disp(''c'')}/disp(''t'')'), [0 0 1]), {'en A', 'en A1', '|', 'du A', 'du A1', '|', 'du A', 'c', 'ex A1', 'ex A', 't', 'en B', 'en B1', '|'});
% To the edge of a state: its default transition follows, condition action first, then the transition action.
is(order(sprintf(base, '', 'A -> B [u == 1]'), [0 1]), {'en A', 'en A1', '|', 'ex A1', 'ex A', 'en B', 'dc', 'dt', 'en B1', '|'});
% A transition to itself leaves and enters the state; an inner one does not.
is(order(sprintf(base, '', 'A -> A [u == 1]/disp(''t'')'), [0 1]), {'en A', 'en A1', '|', 'ex A1', 'ex A', 't', 'en A', 'en A1', '|'});
is(order(sprintf(base, ' A -> A2 [u == 1]/disp(''t'')', ''), [0 1 1]), {'en A', 'en A1', '|', 'du A', 'ex A1', 't', 'A2', '|', 'du A', 'ex A2', 't', 'A2', '|'});
is(order(sprintf(base, '', 'A -> A.A2 [u == 1]'), [0 1]), {'en A', 'en A1', '|', 'ex A1', 'ex A', 'en A', 'A2', '|'});
% Outer states are asked before inner ones, and within one state in the order written.
is(order(sprintf(base, ' A1 -> A2 [u > 0]{disp(''in'')}', sprintf('A -> B [u > 1]{disp(''1'')}\nA -> A [u > 1]{disp(''2'')}')), [0 1 2]), {'en A', 'en A1', '|', 'du A', 'in', 'ex A1', 'A2', '|', '1', 'ex A2', 'ex A', 'en B', 'dc', 'dt', 'en B1', '|'});
% From a substate to the edge of the state around it: from the inside that state stays active.
is(order(sprintf(base, ' A1 -> A [u == 1]/disp(''t'')', ''), [0 1]), {'en A', 'en A1', '|', 'du A', 'ex A1', 't', 'en A1', '|'});

% --- junctions: condition actions happen on the way, transition actions only at the end; dead ends are left again ---
j = 'state A\n exit: disp(''ex A'');\nend\nstate B\n entry: disp(''en B'');\nend\njunction P\njunction Q\n-> A\nA -> P {disp(''p'')}/disp(''tp'')\nA -> B [u == 3]{disp(''last'')}\nP -> Q [u > 0]{disp(''q'')}/disp(''tq'')\nP -> B [u == 2]{disp(''b'')}/disp(''tb'')\nQ -> B [u == 1]{disp(''r'')}/disp(''tr'')\n';
is(order(sprintf(j), [0 0]), {'|', 'p', '|'});
is(order(sprintf(j), [0 1]), {'|', 'p', 'q', 'r', 'ex A', 'tp', 'tq', 'tr', 'en B', '|'});
is(order(sprintf(j), [0 2]), {'|', 'p', 'q', 'b', 'ex A', 'tp', 'tb', 'en B', '|'});
is(order(sprintf(j), [0 3]), {'|', 'p', 'q', 'last', 'ex A', 'en B', '|'});
% A junction that leads nowhere ends the search: the state stays, and its during action runs.
is(order(sprintf('state A\n during: disp(''du'');\n exit: disp(''ex'');\nend\nstate B\nend\njunction E\n-> A\nA -> E {disp(''e'')}\nA -> B {disp(''never'')}\n'), [0 0]), {'|', 'e', 'du', '|'});

% --- parallel states and history ---
p = 'parallel\nstate P\n en: disp(''en P''); du: disp(''du P''); ex: disp(''ex P'');\nend\nstate Q\n en: disp(''en Q''); du: disp(''du Q''); ex: disp(''ex Q'');\nend\n';
is(order(sprintf(p), [0 0]), {'en P', 'en Q', '|', 'du P', 'du Q', '|'});
w = ['state W\n parallel\n ex: disp(''ex W'');\n state P\n  en: disp(''en P''); ex: disp(''ex P'');\n end\n state Q\n  en: disp(''en Q''); ex: disp(''ex Q'');\n  state Q1\n  end\n  state Q2\n   en: disp(''en Q2'');\n  end\n  -> Q1\n end\n state R\n  en: disp(''en R''); ex: disp(''ex R'');\n end\nend\nstate Z\nend\n-> Z\nZ -> W.Q.Q2 [u == 1]\nW -> Z [u == 2]\n'];
is(order(sprintf(w), [0 1 2]), {'|', 'en P', 'en Q', 'en Q2', 'en R', '|', 'ex R', 'ex Q', 'ex P', 'ex W', '|'});
h = 'state On\n %s\n state Lo\n  en: disp(''lo'');\n end\n state Hi\n  en: disp(''hi'');\n end\n -> Lo\n Lo -> Hi [u == 1]\nend\nstate Off\nend\n-> On\nOn -> Off [u == 2]\nOff -> %s [u == 3]\n';
is(order(sprintf(h, 'history H', 'On'), [0 1 2 3]), {'lo', '|', 'hi', '|', '|', 'hi', '|'});
is(order(sprintf(h, '', 'On'), [0 1 2 3]), {'lo', '|', 'hi', '|', '|', 'lo', '|'});
is(order(sprintf(h, 'history H', 'On.H'), [0 1 2 3]), {'lo', '|', 'hi', '|', '|', 'hi', '|'});

% --- events of the chart: sending one runs the chart at once ---
e = 'parallel\nevent E local\nstate A\n du: disp(''a1''); %s; disp(''a2'');\nend\nstate B\n state B1\n  ex: disp(''ex B1'');\n end\n state B2\n  en: disp(''en B2'');\n end\n -> B1\n B1 -> B2 E\n B2 -> B1 E\nend\n';
is(order(sprintf(['local n = 0\n' e], 'if n == 0, n = 1; send(E); end'), [0 0]), {'|', 'a1', 'a1', 'a2', 'ex B1', 'en B2', 'a2', '|'});
is(order(sprintf(e, 'send(E, B)'), [0 0]), {'|', 'a1', 'ex B1', 'en B2', 'a2', '|'});
is(order(sprintf(e, 'B.E'), [0 0]), {'|', 'a1', 'ex B1', 'en B2', 'a2', '|'});
% What the event makes inactive does not finish its action.
is(order(sprintf('event E local\nstate A\n en: disp(''a'');\n du: disp(''d1''); E; disp(''d2'');\n ex: disp(''ex A'');\nend\nstate B\n en: disp(''b'');\nend\n-> A\nA -> B E\n'), [0 0 0]), {'a', '|', 'd1', 'ex A', 'b', '|', '|'});
is(order(sprintf('event E local\nstate A\nend\nstate B\n en: disp(''b'');\nend\nstate C\n en: disp(''c'');\nend\n-> A\nA -> C E\nA -> B {E; disp(''no'')}\n'), [0 0]), {'|', 'c', '|'});
bad(@() order(sprintf('event E local\nstate A\n du: E;\nend\n-> A\n'), [0 0]), 'without end');

% --- counting events and time ---
is(order(sprintf('state A\n on after(2, tick): disp(''after'');\n on before(2, tick): disp(''before'');\n on at(3, tick): disp(''at'');\n on every(2, tick): disp(''every'');\n du: disp(temporalCount(tick));\nend\n-> A\n'), zeros(1, 5)), ...
  {'|', '1', 'before', '|', '2', 'after', 'every', '|', '3', 'after', 'at', '|', '4', 'after', 'every', '|'});
y = run(sprintf('output y = 0\nstate A\n en: y = 1;\nend\nstate B\n en: y = 2;\nend\nstate C\n en: y = 3;\nend\n-> A\nA -> B after(3, tick)\nB -> C after(20, msec)\nC -> A [after(0.03, sec) && u == 0]\n'), zeros(1, 9), 0.01); chk(y, [1 1 1 2 2 3 3 3 1]);
y = run(sprintf('output n = 0\nstate A\n on every(2, sec): n = n + 1;\n on at(3, sec): n = n + 100;\n on before(1.5, sec): n = n + 1000;\nend\n-> A\n'), zeros(1, 6), 1); chk(y, [0 1000 1001 1101 1102 1102]);
% With a variable step, the simulation stops where a time runs out.
new_system('v'); set_param('v', 'SaveFormat', 'Array'); add_block('built-in/Chart', 'v/c', 'Chart', sprintf('output y = 0\nstate A\n on every(0.7, sec): y = y + 1;\nend\n-> A\n')); add_block('built-in/Outport', 'v/y'); add_line('v', 'c/1', 'y/1'); o = sim('v', 'StopTime', '3'); close_system('v', 0);
for t = 0.7:0.7:2.8, assert(min(abs(o.tout - t)) < 1e-9); end, chk(o.yout(end), 4);

% --- in, changes of data, activity as an output ---
y = run(sprintf('parallel\noutput y = 0\noutput a active P.P2\nstate P\n state P1\n end\n state P2\n end\n -> P1\n P1 -> P2 [u == 1]\n P2 -> P1 [u == 0]\nend\nstate Q\n en, du: y = in(P.P2) + 10*hasChanged(u) + 100*hasChangedTo(u, 1) + 1000*hasChangedFrom(u, 1);\nend\n'), [0 1 1 0 2]);
chk(y, [0 0; 111 1; 1 1; 1010 0; 10 0]);

% --- data: scopes, sizes, types, first values ---
k0 = 4;
[y, c] = run(sprintf(['output y int32 = 1\noutput m (2,3) = [1 2 3; 4 5 6]\noutput b boolean\nconstant c = 5\nparameter k0\nlocal s uint8 = 250\ntemporary q = 7\nstate A\n local k (2) = 3\n en: y = c + k0/3; b = y;\n du: k(1) = k(1) + 1; m(2, :) = k(1); s = s + 10; q = q + 1; y = double(s) + q/2;\nend\n-> A\n']), [0 0 0]);
chk(y, [6 1 4 2 5 3 6 1; 259 1 4 2 4 3 4 1; 259 1 5 2 5 3 5 1]); assert(isequal(c, {'int32', 'double', 'logical'}));
bad(@() run(sprintf('constant c = 1\nstate A\n en: c = 2;\nend\n-> A\n'), 0), 'constant ''c'' cannot be changed');
bad(@() run(sprintf('state A\n en: u = 2;\nend\n-> A\n'), 0), 'input ''u'' cannot be changed');
bad(@() run(sprintf('parameter nowhere\nstate A\nend\n-> A\n'), 0), 'nowhere');
bad(@() run(sprintf('local z ''fixdt(1,16,2)''\nstate A\nend\n-> A\n'), 0), 'fixdt(1,16,2)');
bad(@() run(sprintf('local z (2) = 0\nstate A\n en: z = [1 2 3];\nend\n-> A\n'), 0), 'size of ''z'' changed');
bad(@() run(sprintf('state A\n en: undefined_thing(3);\nend\n-> A\n'), 0), 'undefined_thing');

% --- functions: flow charts, MATLAB text, truth tables ---
f = ['output y = 0\nlocal calls = 0\n' ...
  'function r = fact(n)\n temporary i = 1\n junction A\n junction B\n -> A {r = 1; i = 1;}\n A -> A [i <= n]{r = r*i; i = i + 1;}\n A -> B {calls = calls + 1;}\nend\n' ...
  'function r = fib(n)\n junction A\n junction B\n -> A\n A -> B [n < 2]{r = n;}\n A -> B {r = fib(n - 1) + fib(n - 2);}\nend\n' ...
  'matlab [a, b] = two(x)\n | function [a, b] = two(x)\n | %% text\n | if x > 0\n |   a = helper(x); b = nargin;\n | else\n |   a = 0; b = 0;\n | end\n | calls = calls + 10;\n | end\n | function r = helper(x)\n | r = 2*x;\n | end\nend\n' ...
  'table r = t(x, z)\n | x > 0 : T T F -\n | z > 0 : T F - -\n | actions : 1 2 LOW 1+2\n | 1 : r = 1;\n | 2 : r = 2;\n | LOW : r = 3;\nend\n'];
y = run(sprintf([f 'state S\n local a = 0\n local b = 0\n en: y = fact(5) + fib(10)/1000; [a, b] = two(3); y = y + a*1e3 + b*1e4; y = y + calls*1e5;\n du: y = t(u, 1)*100 + t(u, -1)*10 + t(-u, 1);\nend\n-> S\n']), [0 1 -1]); chk(y, [1116120.055 123 331]);
is(order(sprintf('function f(k)\n junction A\n -> A {disp(k)}/disp(''end'')\nend\nstate S\n en: f(4);\nend\n-> S\n'), 0), {'4', 'end', '|'});
bad(@() run(sprintf([f 'state S\n en: y = fact(1, 2);\nend\n-> S\n']), 0), 'Too many input');
bad(@() run(sprintf('function f(k)\n junction A\n -> A {f(k)}\nend\nstate S\n en: f(4);\nend\n-> S\n'), 0), 'calls itself');
% A chart without states runs its flow chart at every step; loops may be long.
y = run(sprintf('output y = 0\nlocal i = 0\njunction A\njunction B\n-> A {i = 0;}\nA -> A [i < 3000]{i = i + 1;}\nA -> B {y = y + i + u;}\n'), [1 2 3]); chk(y, [3001 6003 9006]);

% --- the C language ---
y = run(sprintf(['option C\noutput y = 0\noutput i int32 = 7\nlocal x (3) = 0\nlocal w (2,2) first 1 = 0\nstate A\n entry: x[0] = 5; x[2] = 0x1F; w[1][2] = 1.5F; /* note */ i = 7.9; // cut off\n y = x[0] + x[2]/10 + w[1][2]*100;\n during:\n  y++; y *= 2; i--;\n  i += 3;\nend\nstate B\n en: y = !(u != 5) && pow(2, 3) == 8;\nend\n-> A\nA -> B [u == 5 && x[0] == 5]{y -= 1;}\n']), [0 0 5 5]); chk(y, [158.1 7; 318.2 9; 1 9; 1 9]);
bad(@() run(sprintf('option C\nstate A\n en: u << 2;\nend\n-> A\n'), 0), 'operator ''<<''');

% --- input events come as one vector at the trigger port ---
c = sprintf('input u\noutput y = 0\nevent up rising\nevent dn falling\nevent out output\nstate A\n en: y = 0;\n on up: y = y + 1;\n on dn: y = y + 10; out;\nend\n-> A\n');
new_system('ev'); set_param('ev', 'SaveFormat', 'Array', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '5'); add_block('built-in/Chart', 'ev/c', 'Chart', c);
assert(isequal(get_param('ev/c', 'Ports'), [1 2 0 1]));
e1 = [0:5; 0 1 0 1 1 0]'; e2 = [0:5; 1 1 0 1 1 0]'; add_block('built-in/FromWorkspace', 'ev/a', 'VariableName', 'e1'); add_block('built-in/FromWorkspace', 'ev/b', 'VariableName', 'e2'); add_block('built-in/Mux', 'ev/m', 'Inputs', '2'); add_block('built-in/Constant', 'ev/u');
add_block('simulink/Ports & Subsystems/Function-Call Subsystem', 'ev/f'); add_block('built-in/Outport', 'ev/y'); add_block('built-in/Outport', 'ev/z');
add_line('ev', {'u/1', 'a/1', 'b/1', 'm/1', 'c/1', 'c/1', 'c/2', 'f/1'}, {'c/1', 'm/1', 'm/2', 'c/Trigger', 'y/1', 'f/1', 'f/Trigger', 'z/1'});
o = sim('ev'); chk(o.yout, [0 0; 0 0; 10 10; 11 10; 11 10; 21 21]);
for x = {'ev.slx', 'ev.mdl'}
  x = fullfile(d, x{1}); save_system('ev', x); close_system('ev'); load_system(x); assert(isequal(get_param('ev/c', 'Ports'), [1 2 0 1])); q = sim('ev'); chk(q.yout, o.yout);
end
close_system('ev', 0);

% --- first states before the first step; a period of its own; continuous charts ---
c = 'output y = 0\nstate A\n en: y = 1;\nend\nstate B\n en: y = 2;\nend\n-> A\nA -> B\n';
chk(run(sprintf(c), [0 0]), [1 2]); chk(run(sprintf(['option initialize\n' c]), [0 0]), [2 2]);
b = sprintf('option continuous\noutput y = 0\noutput n = 0\nlocal h continuous = 10\nlocal v continuous = 0\nstate Fall\n du: h_dot = v; v_dot = -9.81; y = h;\nend\n-> Fall\nFall -> Fall [h <= 0 && v < 0]{v = -0.8*v; n = n + 1;}\n');
new_system('bb'); set_param('bb', 'SaveFormat', 'Array', 'RelTol', '1e-8', 'AbsTol', '1e-10', 'StopTime', '5'); add_block('built-in/Chart', 'bb/c', 'Chart', b); add_block('built-in/Outport', 'bb/y'); add_block('built-in/Outport', 'bb/n'); add_line('bb', {'c/1', 'c/2'}, {'y/1', 'n/1'}); o = sim('bb');
t1 = sqrt(2*10/9.81); v1 = 0.8*9.81*t1; t2 = t1 + 2*v1/9.81; v2 = 0.8*v1; k = o.tout > t2 + 1e-6 & o.tout < t2 + 2*v2/9.81 - 1e-6; s = o.tout(k) - t2; chk(o.yout(k, 1), v2*s - 9.81/2*s.^2, 1e-5); chk(o.yout(end, 2), 2); assert(sum(k) > 5); close_system('bb', 0);

% --- commands ---
new_system('m'); add_block('built-in/Chart', 'm/c', 'Chart', sprintf('output y = 0\n'));
add_state('m/c', 'A', 'Entry', 'y = 1;', 'Decomposition', 'PARALLEL_AND'); add_state('m/c', 'A.P', 'During', 'y = y + 1;'); add_state('m/c', 'A.Q'); add_state('m/c', 'J', 'Type', 'history', 'Position', [1 2 14 14]);
add_transition('m/c', '', 'A'); add_chart_data('m/c', 'c', 'Constant', 3); add_chart_data('m/c', 'e', 'Local event'); add_chart_function('m/c', 'r = f(x)', sprintf('function r = f(x)\nr = x;\nend'));
t = get_param('m/c', 'Chart'); assert(contains(t, 'parallel') && contains(t, 'constant c = 3') && contains(t, 'event e local') && contains(t, 'history J') && contains(t, '| r = x;'), '%s', t);
bad(@() add_transition('m/c', 'A', 'nobody'), 'nobody'); bad(@() add_state('m/c', 'A'), 'already'); close_system('m', 0);

sfnew('-C', 'fresh'); add_state('fresh/Chart', 'A'); assert(startsWith(get_param('fresh/Chart', 'Chart'), 'option C')); close_system('fresh', 0); bad(@() sfnew('-Perl'), '-Perl');

rmdir(d, 's');

function s = order(chart, u)
% What the actions print, with a bar after every step.
s = evalc('run([''input u'' newline ''output z = 0'' newline chart newline], u, 1, true);');
s = strtrim(strsplit(strtrim(s), newline)); s = s(~cellfun(@isempty, s));
% The first bar comes from the trial call that tells the size of the output.
assert(strcmp(s{1}, '|')); s = s(2:end);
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
