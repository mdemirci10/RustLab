% Charts, part three: atomic subcharts and subsystems that are called.
d = tempname; mkdir(d);

% --- atomic subcharts ---
new_system('ta'); done = onCleanup(@() close_system('ta', 0)); set_param('ta', 'SaveFormat', 'Array', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '6');
add_block('built-in/Clock', 'ta/u'); add_block('built-in/Outport', 'ta/y');
top = ['input u\noutput y = 0\nlocal gain = 10\nlocal k = 100\nstate Off\n during: k = k + 1;\nend\nstate On\n atomic\n map v = 2*u\n map w = y\n map p = 3\n entry: y = k;\nend\n-> Off\nOff -> On [u == 2]\nOn -> Off [u == 5]\n'];
in = ['input v\noutput w\nlocal gain = 1\nlocal k = 0\nparameter p\nstate A\n during: k = k + 1; w = v + gain + p*k;\nend\nstate B\n entry: w = -k;\nend\n-> A\nA -> B [k == 2]\n'];
add_block('built-in/Chart', 'ta/c', 'Chart', sprintf(top)); set_param('ta/c/On', 'Chart', sprintf(in)); add_line('ta', {'u/1', 'c/1'}, {'c/1', 'y/1'});
% Its k and gain are its own; entry: y = k uses that of the chart around it: 100 + 1.
y = [0 0 101 6+1+3 8+1+6 15 15]'; r = sim('ta'); chk(r.yout, y);
for x = {'ta.slx', 'ta.mdl', 'ta.slx'}
  x = fullfile(d, x{1}); save_system('ta', x); close_system('ta'); load_system(x); r = sim('ta'); chk(r.yout, y);
  assert(contains(get_param('ta/c/On', 'Chart'), 'parameter p') && contains(get_param('ta/c', 'Chart'), 'map v = 2*u'));
end
bad2 = @(a, b, w) bad(@() swap('ta/c', strrep(sprintf(top), a, b)), w);
bad2('2*u', 'zz', 'not in the chart around it'); bad2(' map w = y', ' map q = y', 'no input, output or parameter named ''q''');
bad2([' map w = y' newline], '', '''w'' stands for ''w'''); bad2(' atomic', sprintf(' atomic\n state Z\n end'), 'holds nothing here');
bad2('input u', sprintf('option C\ninput u'), 'action language');
c0 = get_param('ta/c/On', 'Chart'); set_param('ta/c/On', 'Chart', strrep(c0, 'k = k + 1', 'k = k + 1; v = 2')); bad(@() sim('ta'), 'input ''v'' cannot be changed'); set_param('ta/c/On', 'Chart', c0);
set_param('ta/c/On', 'Chart', strrep(c0, 'k == 2', 'u > 0 && k == 2')); bad(@() sim('ta'), '''u'''); set_param('ta/c/On', 'Chart', c0);
% A new name goes to the inside, too.
set_param('ta/c', 'Chart', strrep(sprintf(top), 'On', 'Run')); r = sim('ta'); chk(r.yout, y); assert(contains(get_param('ta/c/Run', 'Chart'), 'parameter p'));
clear done
% From a library, twice with different maps, in parallel.
lib = 'tl_charts'; new_system(lib, 'Library'); add_block('built-in/Chart', [lib '/Count'], 'Chart', sprintf('input on\noutput n = 0\nlocal m = 0\nstate S\n du: if on, m = m + 1; end, n = m;\nend\n')); save_system(lib, fullfile(d, [lib '.slx'])); close_system(lib);
new_system('tb'); done = onCleanup(@() close_system('tb', 0)); set_param('tb', 'SaveFormat', 'Array', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '4'); add_block('built-in/Clock', 'tb/u');
add_block('built-in/Chart', 'tb/c', 'Chart', sprintf('parallel\ninput u\noutput a = 0\noutput b = 0\nstate P\n atomic\n map on = u > 2\n map n = a\nend\nstate Q\n atomic\n map on = u > 0\n map n = b\nend\n'), 'SampleTime', '-1');
addpath(d); load_system(lib); for k = 'PQ', delete_block(['tb/c/' k]); add_block([lib '/Count'], ['tb/c/' k]); end, close_system(lib);
for k = 1:2, add_block('built-in/Outport', sprintf('tb/y%d', k)); add_line('tb', sprintf('c/%d', k), sprintf('y%d/1', k)); end, add_line('tb', 'u/1', 'c/1');
r = sim('tb'); chk(r.yout, [0 0 0 1 2; 0 1 2 3 4]'); save_system('tb', fullfile(d, 'tb.slx')); close_system('tb'); load_system(fullfile(d, 'tb.slx')); r = sim('tb'); chk(r.yout, [0 0 0 1 2; 0 1 2 3 4]');
rmpath(d); clear done
% An atomic box holds functions and data.
new_system('tc'); done = onCleanup(@() close_system('tc', 0)); set_param('tc', 'SaveFormat', 'Array', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '2');
add_block('built-in/Chart', 'tc/c', 'Chart', sprintf('output y = 0\nbox B\n atomic\nend\nstate S\n en, du: y = B.next(2);\nend\n')); set_param('tc/c/B', 'Chart', sprintf('local n = 1\nmatlab r = next(k)\n | function r = next(k)\n | n = n*k; r = n;\n | end\nend\n')); add_block('built-in/Outport', 'tc/y'); add_line('tc', 'c/1', 'y/1');
r = sim('tc'); chk(r.yout, [2 4 8]'); clear done

% --- subsystems as functions of a chart ---
new_system('ts'); done = onCleanup(@() close_system('ts', 0)); set_param('ts', 'SaveFormat', 'Array', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '4');
add_block('built-in/Clock', 'ts/u'); add_block('built-in/Outport', 'ts/y'); add_block('built-in/Chart', 'ts/c', 'Chart', sprintf('input u\noutput y = 0\nstate S\n du: if u ~= 3, [y, q] = acc(u, 10); y = y + q; end\nend\n')); add_line('ts', {'u/1', 'c/1'}, {'c/1', 'y/1'});
bad(@() sim('ts'), 'acc');
add_chart_function('ts/c', '[s, p] = acc(a, b)', '', 'simulink');
% s adds up what it was called with; p is a*b.
add_block('built-in/Sum', 'ts/c/acc/sum'); add_block('built-in/UnitDelay', 'ts/c/acc/z'); add_block('built-in/Product', 'ts/c/acc/x'); set_param('ts/c/acc/z', 'SampleTime', '-1');
add_line('ts/c/acc', {'a/1', 'z/1', 'sum/1', 'sum/1', 'a/1', 'b/1', 'x/1'}, {'sum/1', 'sum/2', 'z/1', 's/1', 'x/1', 'x/2', 'p/1'});
y = [0 1+10 3+20 23 7+40]'; r = sim('ts'); chk(r.yout, y); r = sim('ts'); chk(r.yout, y);
for x = {'ts.slx', 'ts.mdl', 'ts.slx'}, x = fullfile(d, x{1}); save_system('ts', x); close_system('ts'); load_system(x); r = sim('ts'); chk(r.yout, y); end
bad(@() evalc('slbuild(''ts'', ''GenerateCodeOnly'', true);'), 'Simulink functions');
add_block('built-in/Integrator', 'ts/c/acc/i'); bad(@() sim('ts'), 'continuous states'); delete_block('ts/c/acc/i');
set_param('ts/c/acc/z', 'SampleTime', '1'); bad(@() sim('ts'), 'inherit their sample time'); clear done

% --- Simulink Function and Function Caller blocks ---
new_system('tf'); done = onCleanup(@() close_system('tf', 0)); set_param('tf', 'SaveFormat', 'Array', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '3');
add_block('simulink/User-Defined Functions/Simulink Function', 'tf/F'); p = get_param('tf/F', 'Ports'); assert(sum(p) == 0); add_block('built-in/Clock', 'tf/u');
q = find_system('tf/F', 'BlockType', 'TriggerPort'); set_param(q{1}, 'FunctionName', 'twice'); q = find_system('tf/F', 'BlockType', 'ArgIn'); q = strrep(q{1}, 'tf/F/', ''); o = find_system('tf/F', 'BlockType', 'ArgOut'); o = strrep(o{1}, 'tf/F/', '');
delete_line('tf/F', [q '/1'], [o '/1']); add_block('built-in/Gain', 'tf/F/g', 'Gain', '2'); add_line('tf/F', {[q '/1'], 'g/1'}, {'g/1', [o '/1']});
add_block('built-in/FunctionCaller', 'tf/k', 'FunctionPrototype', 'y = twice(u)'); add_block('built-in/Outport', 'tf/y'); add_line('tf', {'u/1', 'k/1'}, {'k/1', 'y/1'});
add_block('built-in/Chart', 'tf/c', 'Chart', sprintf('input u\noutput y = 0\nstate S\n en, du: y = twice(u + 1);\nend\n')); add_block('built-in/Outport', 'tf/z'); add_line('tf', {'u/1', 'c/1'}, {'c/1', 'z/1'});
y = [0 2 4 6; 2 4 6 8]'; r = sim('tf'); chk(r.yout, y); save_system('tf', fullfile(d, 'tf.slx')); close_system('tf'); load_system(fullfile(d, 'tf.slx')); r = sim('tf'); chk(r.yout, y);
% MATLAB functions call them as well.
add_block('simulink/User-Defined Functions/MATLAB Function', 'tf/m', 'Script', sprintf('function y = g(u)\ny = twice(u) - 1;\nend')); add_block('built-in/Outport', 'tf/v'); add_line('tf', {'u/1', 'm/1'}, {'m/1', 'v/1'}); r = sim('tf'); chk(r.yout, [y, y(:, 1) - 1]);
bad(@() twice(3), 'twice');
set_param('tf/k', 'FunctionPrototype', 'y = thrice(u)'); bad(@() sim('tf'), 'function ''thrice''');
add_block('built-in/FunctionCaller', 'tf/F/me', 'FunctionPrototype', 'y = twice(u)'); add_line('tf/F', [q '/1'], 'me/1'); set_param('tf/k', 'FunctionPrototype', 'y = twice(u)'); bad(@() sim('tf'), 'must not call itself');
clear done, rmdir(d, 's');
function swap(b, t)
old = get_param(b, 'Chart'); sub = get_param([b '/On'], 'Chart'); back = onCleanup(@() cellfun(@(x, y) set_param(x, 'Chart', y), {b, [b '/On']}, {old, sub}));
set_param(b, 'Chart', t); m = strtok(b, '/'); sim(m);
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
