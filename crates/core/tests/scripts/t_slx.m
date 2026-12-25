% Models kept as .slx files.
d = tempname; mkdir(d); old = cd(d);

% --- a diagram with settings, a subsystem, names, logging and notes ---
new_system('a'); set_param('a', 'SaveFormat', 'Array');
add_block('simulink/Sources/Sine Wave', 'a/s', 'Frequency', '2', 'Position', [20 20 50 50]);
add_block('simulink/Math Operations/Gain', 'a/k', 'Gain', '3 & <4>*0 + 1', 'Position', [100 20 130 50]);
set_param('a/k', 'Gain', '3');
add_block('simulink/Ports & Subsystems/Subsystem', 'a/Sub 1', 'Position', [200 20 260 60]);
add_block('simulink/Continuous/Integrator', 'a/Sub 1/x', 'InitialCondition', '1');
delete_line('a/Sub 1', 'In1/1', 'Out1/1');
add_line('a/Sub 1', 'In1/1', 'x/1'); add_line('a/Sub 1', 'x/1', 'Out1/1');
add_block('simulink/Sinks/Out1', 'a/o', 'Position', [340 30 370 44]);
add_block('simulink/Sinks/Scope', ['a/Sc' newline 'ope'], 'Position', [340 100 370 130]);
add_line('a', 's/1', 'k/1'); add_line('a', 'k/1', 'Sub 1/1'); add_line('a', 'Sub 1/1', 'o/1'); add_line('a', 'Sub 1/1', 'Sc ope/1');
h = get_param('a/k', 'PortHandles'); set_param(h.Outport(1), 'DataLogging', 'on', 'Name', 'big');
add_note('a', sprintf('Two lines\nand "quotes" & <tags>'));
set_param('a', 'StopTime', '3', 'Solver', 'ode23', 'RelTol', '1e-6');
r = sim('a'); y = r.yout;
assert(max(abs(y - (1 + 1.5 * (1 - cos(2 * r.tout))))) < 1e-4);
save_system('a'); assert(exist('a.slx', 'file') > 0); close_system('a');
load_system('a');
assert(strcmp(get_param('a', 'Solver'), 'ode23') && strcmp(get_param('a', 'StopTime'), '3'));
assert(isequal(get_param('a/k', 'Position'), [100 20 130 50]) && strcmp(get_param('a/Sub 1/x', 'InitialCondition'), '1'));
assert(strcmp(get_param('a/Sc ope', 'BlockType'), 'Scope'));
r2 = sim('a'); assert(isequal(r2.yout, y) && isequal(r2.logsout.getElement('big').Values.Data, r.logsout{1}.Values.Data));
% The same model through both formats gives the same file contents.
save_system('a', 'b.mdl'); close_system('b'); load_system('b.mdl'); save_system('b', 'c.slx'); close_system('c');
load_system('c'); r3 = sim('c'); assert(isequal(r3.yout, y)); close_system('c');

% --- parts of the archive ---
if exist('unzip'), n = unzip('a.slx', 'parts');
  for p = {'[Content_Types].xml', '_rels/.rels', 'simulink/blockdiagram.xml', 'simulink/_rels/blockdiagram.xml.rels', 'simulink/systems/system_root.xml', 'simulink/configSet0.xml', 'metadata/coreProperties.xml'}
    assert(exist(fullfile('parts', p{1}), 'file') > 0, p{1});
  end
  t = fileread('parts/simulink/systems/system_root.xml'); assert(contains(t, '&lt;tags&gt;'));
end

% --- functions, charts, masks ---
new_system('f'); set_param('f', 'SaveFormat', 'Array');
add_block('simulink/Sources/Clock', 'f/t');
add_block('simulink/User-Defined Functions/MATLAB Function', 'f/fcn', 'Script', sprintf('function [y, z] = fcn(u)\n%% a < b & c\ny = u^2; z = "x" == "x";\n'));
add_block('simulink/Sinks/Out1', 'f/o1'); add_block('simulink/Sinks/Out1', 'f/o2');
add_line('f', 't/1', 'fcn/1'); add_line('f', 'fcn/1', 'o1/1'); add_line('f', 'fcn/2', 'o2/1');
add_block('simulink/Ports & Subsystems/Subsystem', 'f/m');
set_param('f/m', 'Mask', 'on', 'MaskPrompts', {'Gain:', 'Kind:'}, 'MaskVariables', 'g=@1;kind=@2;', 'MaskStyles', {'edit', 'popup(slow|fast)'}, 'MaskValues', {'5', 'fast'}, 'MaskDisplay', 'disp(''hi'')', 'MaskType', 'My gain');
delete_line('f/m', 'In1/1', 'Out1/1'); add_block('built-in/Gain', 'f/m/k', 'Gain', 'g*kind'); add_line('f/m', 'In1/1', 'k/1'); add_line('f/m', 'k/1', 'Out1/1');
add_block('built-in/Outport', 'f/o3'); add_line('f', 't/1', 'm/1'); add_line('f', 'm/1', 'o3/1');
r = sim('f', 'StopTime', '2', 'Solver', 'ode1', 'FixedStep', '0.5'); t = r.tout;
assert(isequal(r.yout, [t.^2, ones(size(t)), 10*t]));
for ext = {'.slx', '.mdl'}
  save_system('f', ['f' ext{1}]); close_system('f'); load_system(['f' ext{1}]);
  assert(isequal(get_param('f/m', 'MaskValues'), {'5'; 'fast'}) && strcmp(get_param('f/m', 'MaskType'), 'My gain') && strcmp(get_param('f/m', 'kind'), 'fast'));
  q = sim('f', 'StopTime', '2', 'Solver', 'ode1', 'FixedStep', '0.5'); assert(isequal(q.yout, r.yout), ext{1});
end

% --- links to a library file, and another model as a block ---
new_system('mylib', 'Library');
add_block('built-in/SubSystem', 'mylib/Twice'); delete_line('mylib/Twice', 'In1/1', 'Out1/1');
add_block('built-in/Gain', 'mylib/Twice/g', 'Gain', 'a'); add_line('mylib/Twice', 'In1/1', 'g/1'); add_line('mylib/Twice', 'g/1', 'Out1/1');
set_param('mylib/Twice', 'Mask', 'on', 'MaskVariables', 'a=@1;', 'MaskPrompts', {'Factor'}, 'MaskValues', {'2'});
save_system('mylib');
new_system('u'); set_param('u', 'SaveFormat', 'Array'); add_block('built-in/Constant', 'u/c', 'Value', '7'); add_block('mylib/Twice', 'u/tw', 'a', '3'); add_block('built-in/Outport', 'u/o');
add_line('u', 'c/1', 'tw/1'); add_line('u', 'tw/1', 'o/1');
assert(strcmp(get_param('u/tw', 'LinkStatus'), 'resolved') && strcmp(get_param('u/tw', 'ReferenceBlock'), 'mylib/Twice'));
save_system('u'); close_system('u'); close_system('mylib', 0);
r = sim('u'); assert(r.yout(end) == 21);
% A change of the library shows in the model.
load_system('mylib'); set_param('mylib/Twice/g', 'Gain', 'a*10'); save_system('mylib'); close_system('mylib');
close_system('u', 0); r = sim('u'); assert(r.yout(end) == 210); close_system('u', 0);
new_system('inner'); set_param('inner', 'SaveFormat', 'Array'); add_block('built-in/Inport', 'inner/i'); add_block('built-in/Gain', 'inner/k', 'Gain', '4'); add_block('built-in/Outport', 'inner/o');
add_line('inner', 'i/1', 'k/1'); add_line('inner', 'k/1', 'o/1'); save_system('inner'); close_system('inner');
new_system('outer'); set_param('outer', 'SaveFormat', 'Array'); add_block('built-in/Constant', 'outer/c'); add_block('simulink/Ports & Subsystems/Model', 'outer/m', 'ModelName', 'inner'); add_block('built-in/Outport', 'outer/o');
add_line('outer', 'c/1', 'm/1'); add_line('outer', 'm/1', 'o/1'); save_system('outer'); close_system('outer');
r = sim('outer'); assert(r.yout(end) == 4); close_system('outer', 0);

cd(old); rmdir(d, 's');
