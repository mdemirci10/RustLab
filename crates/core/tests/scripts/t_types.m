% Fixed-point signals, handles of lines, and lastwarn.

%% fixdt
t = fixdt(1, 16, 4);
assert(isa(t, 'Simulink.NumericType') && t.Slope == 1/16 && strcmp(t.Signedness, 'Signed'));
t = fixdt('ufix8_S0p5_B3'); assert(t.Slope == 0.5 && t.Bias == 3 && t.WordLength == 8 && strcmp(t.Signedness, 'Unsigned'));
t = fixdt('sfix16_En4'); assert(t.FractionLength == 4);
t = fixdt('int8'); assert(t.WordLength == 8 && t.Slope == 1);
t = fixdt(0, 8, 1.5, -2, 1); assert(t.Slope == 1.5/4 && t.Bias == 1);
bad = {{}, {1, 0}, {1, 16, 1.5}, {'sfix'}, {1, 8, -1, 0}};
for b = bad, try, fixdt(b{1}{:}); error('no'); catch e, assert(startsWith(e.identifier, 'Simulink:fixdt')); end, end

%% Rounding, wrapping, saturation and stored integers
c = {
    '1.3', 'fixdt(1,16,4)', '1', 'fixdt(1,16,4)', 'Floor', 'off', 1.3125
    '1.3', 'fixdt(1,16,4)', '3', 'fixdt(1,8,4)', 'Floor', 'off', 3.9375
    '10', 'double', '1', 'fixdt(1,8,4)', 'Floor', 'off', -6
    '10', 'double', '1', 'fixdt(1,8,4)', 'Floor', 'on', 7.9375
    '-1.03', 'double', '1', 'fixdt(1,8,4)', 'Zero', 'on', -1
    '-1.03', 'double', '1', 'fixdt(1,8,4)', 'Floor', 'on', -1.0625
    '10.3', 'double', '1', 'fixdt(0,8,0.5,3)', 'Floor', 'on', 10
    'pi', 'fixdt(1,16)', '1', 'Inherit: Same as input', 'Floor', 'on', round(pi * 2^13) / 2^13
    '[0.1 101]', 'double', '1', 'sfix8_E1', 'Nearest', 'on', [0 102]
    '1.7', 'int8', '2', 'myt', 'Floor', 'on', 4};
myt = fixdt(1, 8, 2);
for k = 1:size(c, 1)
    q = c(k, :); new_system('fx');
    add_block('built-in/Constant', 'fx/a', 'Value', q{1}, 'OutDataTypeStr', q{2});
    add_block('built-in/Gain', 'fx/b', 'Gain', q{3}, 'OutDataTypeStr', q{4}, 'RndMeth', q{5}, 'SaturateOnIntegerOverflow', q{6});
    add_block('built-in/DataTypeConversion', 'fx/c', 'OutDataTypeStr', 'int32', 'ConvertRealWorld', 'Stored Integer (SI)');
    add_block('built-in/Outport', 'fx/y'); add_block('built-in/Outport', 'fx/s');
    add_line('fx', {'a/1', 'b/1', 'b/1', 'c/1'}, {'b/1', 'y/1', 'c/1', 's/1'});
    o = sim('fx', 'StopTime', '0');
    assert(isequal(o.yout{1}.Values.Data, q{7}), 'case %d', k);
    assert(isa(o.yout{2}.Values.Data, 'int32'));
    if k == 7, assert(o.yout{2}.Values.Data == 14); end
    close_system('fx', 0);
end
% The type goes on through delays; an unknown one is an error.
new_system('fx'); add_block('built-in/Constant', 'fx/a', 'Value', '0.3', 'OutDataTypeStr', 'fixdt(1,16,4)');
add_block('built-in/UnitDelay', 'fx/b', 'SampleTime', '1', 'InitialCondition', '0.1'); add_block('built-in/Outport', 'fx/y');
add_line('fx', 'a/1', 'b/1'); add_line('fx', 'b/1', 'y/1');
o = sim('fx', 'StopTime', '2'); assert(isequal(o.yout{1}.Values.Data, [2; 5; 5] / 16));
set_param('fx/a', 'OutDataTypeStr', 'nothing');
try, sim('fx'); error('no'); catch e, assert(strcmp(e.identifier, 'Simulink:DataType:Invalid')); end
close_system('fx', 0);

%% Handles of lines
new_system('hl'); add_block('built-in/Constant', 'hl/a', 'Value', '5'); add_block('built-in/Constant', 'hl/b', 'Value', '[7 8]');
add_block('simulink/Signal Routing/Bus Creator', 'hl/c'); add_block('simulink/Signal Routing/Bus Selector', 'hl/s', 'OutputSignals', 'y'); add_block('built-in/Outport', 'hl/o');
h = add_line('hl', 'a/1', 'c/1'); set_param(h, 'Name', 'x');
h = add_line('hl', 'b/1', 'c/2'); set_param(h, 'Name', 'y');
assert(strcmp(get_param(h, 'Name'), 'y') && get_param(h, 'SrcBlockHandle') == get_param('hl/b', 'Handle') && get_param(h, 'DstBlockHandle') == get_param('hl/c', 'Handle'));
v = add_line('hl', {'c/1', 's/1'}, {'s/1', 'o/1'}); assert(numel(v) == 2);
o = sim('hl', 'StopTime', '0'); assert(isequal(o.yout{1}.Values.Data, [7 8]));
delete_line(v(2)); p = get_param('hl/s', 'LineHandles'); assert(p.Outport == -1);
close_system('hl', 0);

%% lastwarn
warning('a:b', 'first'); [m, id] = lastwarn; assert(strcmp(m, 'first') && strcmp(id, 'a:b'));
lastwarn(''); assert(isempty(lastwarn));
lastwarn('own', 'x:y'); [m, id] = lastwarn; assert(strcmp(m, 'own') && strcmp(id, 'x:y'));

%% System objects, on their own and as a block
a = Accumulator('Gain', 2);
assert(~isLocked(a) && a(1, 2) == 6 && isLocked(a)); [y, n] = step(a, 1, 1); assert(y == 10 && n == 1);
a.Gain = 3; assert(a.Gain == 3 && a(0, 1) == 13); reset(a); assert(a(0, 1) == 3); release(a); assert(~isLocked(a));
new_system('so'); add_block('built-in/DigitalClock', 'so/c', 'SampleTime', '1'); add_block('built-in/Constant', 'so/k', 'Value', '1');
add_block('simulink/User-Defined Functions/MATLAB System', 'so/s', 'System', 'Accumulator', 'Gain', '2');
add_block('built-in/Outport', 'so/y'); add_block('built-in/Outport', 'so/n');
add_line('so', {'c/1', 'k/1', 's/1', 's/2'}, {'s/1', 's/2', 'y/1', 'n/1'});
for k = 1:2, o = sim('so', 'StopTime', '3'); assert(isequal(o.yout{1}.Values.Data, [2; 6; 12; 20])); end
set_param('so/s', 'System', 'onCleanup'); try, sim('so'); error('no'); catch e, assert(contains(e.message, 'matlab.System')); end
close_system('so', 0);

assert(isequal(class(cast(3.6, 'like', int8(1))), 'int8') && cast(3.6, 'like', int8(1)) == 4 && isreal(cast(2, 'like', 1)))
