% Charts, part four: tables as blocks, and charts as objects.
d = tempname; mkdir(d);

% --- state transition tables ---
new_system('sa'); done = onCleanup(@() close_system('sa', 0)); set_param('sa', 'SaveFormat', 'Array', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '7');
add_block('simulink/User-Defined Functions/State Transition Table', 'sa/c'); assert(strcmp(get_param('sa/c', 'SFBlockType'), 'State Transition Table'));
% No line says where it begins: with the first row, on every level.
set_param('sa/c', 'Chart', sprintf('option table\noutput y = 0\nstate A\n en: y = y + 1;\n state A1\n  en: y = y + 10;\n end\n state A2\n  en: y = y + 100;\n end\nend\nstate B\n en: y = 0;\nend\nA.A1 -> A.A2 [after(2, tick)]{y = 5;}\nA -> B [y > 200]\nA.A2 -> A.A1 after(1, tick)\nB -> A\n'));
add_block('built-in/Outport', 'sa/y'); add_line('sa', 'c/1', 'y/1');
% By hand: A1 at 0 (11), A2 at 2 (5+100), A1 at 3 (115), A2 at 5 (105), A1 at 6 (115).
y = [11 11 105 115 115 105 115 115]'; r = sim('sa'); chk(r.yout, y);
for x = {'sa.slx', 'sa.mdl', 'sa.slx'}
  x = fullfile(d, x{1}); save_system('sa', x); close_system('sa'); load_system(x); r = sim('sa'); chk(r.yout, y); assert(startsWith(get_param('sa/c', 'Chart'), 'option table') && strcmp(get_param('sa/c', 'SFBlockType'), 'State Transition Table'));
end
add_state('sa/c', 'C', 'entry', 'y = 7;'); add_transition('sa/c', 'A', 'C', '[y == 115]'); r = sim('sa'); chk(r.yout, [11 11 105 115 7 7 7 7]');
bad(@() add_state('sa/c', 'J', 'type', 'junction'), 'holds states only'); bad(@() add_transition('sa/c', 'C', 'A', '[y > 1]/y = 1;'), 'no transition actions'); clear done

new_system('se'); add_block('built-in/Chart', 'se/c', 'Chart', sprintf('option C\nstate A\n en: error(''a:b'', ''Not supported.'');\nend\n')); bad(@() sim('se'), 'Not supported'); close_system('se', 0);

% --- Truth Table blocks ---
new_system('sb'); done = onCleanup(@() close_system('sb', 0)); set_param('sb', 'SaveFormat', 'Array', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '4');
add_block('simulink/User-Defined Functions/Truth Table', 'sb/c'); assert(strcmp(get_param('sb/c', 'SFBlockType'), 'Truth Table'));
set_param('sb/c', 'Chart', sprintf('option truth\ninput u\noutput y = 0\nlocal n = 0\ntable rules()\n | u > 1 : T T F\n | u > 3 : T F -\n | actions : 1 2 1+3\n | 1 : n = n + 1;\n | 2 : y = -1;\n | 3 : y = n;\nend\n'));
add_block('built-in/Clock', 'sb/u'); add_block('built-in/Outport', 'sb/y'); add_line('sb', {'u/1', 'c/1'}, {'c/1', 'y/1'});
y = [1 2 -1 -1 -1]'; r = sim('sb'); chk(r.yout, y);
for x = {'sb.slx', 'sb.mdl', 'sb.slx'}
  x = fullfile(d, x{1}); save_system('sb', x); close_system('sb'); load_system(x); r = sim('sb'); chk(r.yout, y); assert(strcmp(get_param('sb/c', 'SFBlockType'), 'Truth Table') && contains(get_param('sb/c', 'Chart'), 'u > 1 : T T F'));
end
set_param('sb/c', 'Chart', sprintf('option truth\ntable y = f(u)\n | actions : 1\n | 1 : y = u;\nend')); bad(@() sim('sb'), 'no arguments'); clear done
sfnew('-STT', 'sc'); assert(strcmp(get_param('sc/State Transition Table', 'SFBlockType'), 'State Transition Table')); close_system('sc', 0); sfnew('-TT', 'sd'); close_system('sd', 0); bad(@() sfnew('-X'), '-STT');
% --- charts as objects ---
new_system('so'); done = onCleanup(@() close_system('so', 0)); set_param('so', 'SaveFormat', 'Array', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '5');
add_block('built-in/Chart', 'so/c', 'Chart', ''); rt = sfroot; m = rt.find('-isa', 'Simulink.BlockDiagram', 'Name', 'so'); assert(strcmp(m.Name, 'so'));
ch = rt.find('-isa', 'Stateflow.Chart', 'Path', 'so/c'); assert(isa(ch, 'Stateflow.Chart') && strcmp(ch.Name, 'c') && m.find('-isa', 'Stateflow.Chart') == ch);
ch.ActionLanguage = 'MATLAB'; a = Stateflow.State(ch); a.Name = 'A'; a.Position = [50 50 310 200];
a1 = Stateflow.State(ch); a1.LabelString = sprintf('A1\nen: y = 1;\ndu: y = y + 1;'); a1.Position = [80 120 90 60];
a2 = Stateflow.State(ch); a2.Name = 'A2'; a2.Position = [240 120 90 60]; a2.LabelString = [a2.LabelString sprintf('\nentry: y = 10*u;')];
% Where a state lies tells what it belongs to.
assert(a1.getParent == a && a2.up == a && getParent(a) == ch && isequal(a2.Position, [240 120 90 60]) && strcmp(a1.DuringAction, 'y = y + 1;'));
t = Stateflow.Transition(ch); bad(@() sim('so'), 'no destination'); assert(isempty(t.Source) && isempty(t.Destination));
t.Source = a1; t.Destination = a2; t.SourceOClock = 3; t.DestinationOClock = 9; t.LabelString = '[y > 2]';
assert(t.Source == a1 && t.Destination == a2 && t.getParent == a && isequal(t.SourceEndpoint, [170 150]) && isequal(t.DestinationEndpoint, [240 150]) && isequal(t.MidPoint, [205 150]) && t.SourceOClock == 3 && strcmp(t.Condition, 'y > 2'));
for s = {a, a1}, q = Stateflow.Transition(ch); q.Destination = s{1}; q.DestinationOClock = 0; q.SourceEndpoint = q.DestinationEndpoint - [0 30]; q.MidPoint = q.DestinationEndpoint - [0 15]; end
assert(isequal(q.SourceEndpoint, [125 90]) && isempty(q.Source) && q.getParent == a && ch.defaultTransitions.Destination == a);
u = Stateflow.Data(ch); u.Name = 'u'; u.Scope = 'Input'; y = Stateflow.Data(ch); y.Name = 'y'; y.Scope = 'Output'; y.Props.InitialValue = '0.5'; y.DataType = 'double'; assert(u.Port == 1 && strcmp(y.Props.InitialValue, '0.5'));
add_block('built-in/Clock', 'so/u'); add_block('built-in/Outport', 'so/y'); add_line('so', {'u/1', 'c/1'}, {'c/1', 'y/1'}); r = sim('so'); chk(r.yout, [1 2 3 30 30 30]');
% A junction, another order, and things that are found.
j = Stateflow.Junction(a); j.Position.Center = [205 220]; assert(isequal(j.Position.Center, [205 220]) && strcmp(j.Type, 'CONNECTIVE') && j.getParent == a);
t2 = Stateflow.Transition(ch); t2.Source = a1; t2.Destination = j; t2.LabelString = '[u >= 1]'; t3 = Stateflow.Transition(ch); t3.Source = j; t3.Destination = a2; assert(t2.ExecutionOrder == 2);
t2.ExecutionOrder = 1; assert(t.ExecutionOrder == 2); r = sim('so'); chk(r.yout, [1 10 10 10 10 10]');
assert(numel(ch.find('-isa', 'Stateflow.State')) == 3 && numel(ch.find('-isa', 'Stateflow.State', '-depth', 1)) == 1 && ch.find('-isa', 'Stateflow.State', 'Name', 'A2') == a2 && numel(ch.find('-regexp', 'Name', '^A')) == 3);
assert(numel(ch.find('-isa', 'Stateflow.Junction', '-or', '-isa', 'Stateflow.Data')) == 3 && numel(a1.sourcedTransitions) == 2 && numel(sinkedTransitions(a2)) == 2 && isempty(a2.sourcedTransitions) && numel(rt.find('-isa', 'Stateflow.Transition')) == 5);
v = ch.find('-isa', 'Stateflow.State'); n = arrayfun(@(k) v(k).Name, 1:numel(v), 'UniformOutput', false); assert(isequal(sort(n), {'A', 'A1', 'A2'}));
save_system('so', fullfile(d, 'so.slx')); close_system('so'); load_system(fullfile(d, 'so.slx')); r = sim('so'); chk(r.yout, [1 10 10 10 10 10]');
ch = find(sfroot, '-isa', 'Stateflow.Chart', 'Path', 'so/c'); j = ch.find('-isa', 'Stateflow.Junction'); j.delete; assert(~isvalid(j) && numel(ch.find('-isa', 'Stateflow.Transition')) == 3); bad(@() j.Type, 'Invalid or deleted'); r = sim('so'); chk(r.yout, [1 2 3 30 30 30]');
% A state around others, parallel ones, functions, events.
b = Stateflow.Box(ch); b.Position = [40 40 330 220]; b.Name = 'Big'; assert(strcmp(class(ch.find('Name', 'A').getParent), 'Stateflow.Box')); delete(b); assert(isempty(ch.find('-isa', 'Stateflow.State')));
ch.Decomposition = 'PARALLEL_AND'; p = Stateflow.State(ch); p.LabelString = sprintf('P\nen, du: y = f(u) + g(u);'); q = Stateflow.State(ch); q.Position = [200 10 90 60]; q.LabelString = sprintf('Q\nen, du: y = y*2;'); assert(strcmp(p.Type, 'AND') && q.ExecutionOrder == 2);
f = Stateflow.EMFunction(ch); f.Position = [10 200 90 60]; f.LabelString = 'r = f(x)'; f.Script = sprintf('function r = f(x)\nr = x + 1;\nend'); g = Stateflow.TruthTable(ch); g.Position = [200 200 90 60]; g.LabelString = 'r = g(x)'; g.ConditionTable = {'', 'x > 2', 'T', '-'; '', '', '1', '2'}; g.ActionTable = {'', 'r = 100;'; '', 'r = 0;'};
r = sim('so'); chk(r.yout, 2*[1 2 3 104 105 106]'); assert(isequal(g.ConditionTable, {'', 'x > 2', 'T', '-'; '', '', '1', '2'})); q.ExecutionOrder = 1; r = sim('so'); chk(r.yout, [1 2 3 104 105 106]');
e = Stateflow.Event(ch); e.Name = 'go'; e.Scope = 'Input'; e.Trigger = 'Either'; assert(strcmp(e.Trigger, 'Either') && contains(get_param('so/c', 'Chart'), 'event go either')); e.delete;
bad(@() p.Nothing, 'Unrecognized method, property, or field ''Nothing'''); bad(@() set(p, 'Type', 'OR'), 'can be set'); bad(@() Stateflow.State(3), 'chart or state'); bad(@() set(p, 'Name', '1x'), 'new name'); bad(@() ch.find('-what', 1), 'Unknown option'); t = Stateflow.Transition(ch); close_system('so', 0); new_system('so'); add_block('built-in/Chart', 'so/c'); sim('so'); clear done
rmdir(d, 's');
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
