% Objects, strings and function handles in MAT-files, version 4 files, and reading and writing of bytes.
d = tempname; mkdir(d); F = @(n) fullfile(d, n);
f = fopen(F('Savedpoint.m'), 'w'); fprintf(f, 'classdef Savedpoint\nproperties\nx = 1\ny = {}\nend\nproperties (Dependent)\ntwice\nend\nmethods\nfunction o = Savedpoint(x), if nargin, o.x = x; end, end\nfunction v = get.twice(o), v = 2 * o.x; end\nend\nend\n'); fclose(f);
f = fopen(F('Savednode.m'), 'w'); fprintf(f, 'classdef Savednode < handle\nproperties\nname = ''''\nnext\nend\nmethods\nfunction o = Savednode(n), if nargin, o.name = n; end, end\nend\nend\n'); fclose(f);
f = fopen(F('Savedcolor.m'), 'w'); fprintf(f, 'classdef Savedcolor\nenumeration\nRed, Green, Blue\nend\nend\n'); fclose(f);
f = fopen(F('Savedother.m'), 'w'); fprintf(f, 'classdef Savedother\nproperties\nv = 0\nend\nmethods\nfunction s = saveobj(o), s = struct(''packed'', o.v * 10); end\nend\nmethods (Static)\nfunction o = loadobj(s), o = Savedother; if isstruct(s), o.v = s.packed / 10; end, end\nend\nend\n'); fclose(f);
addpath(d);
% --- values of every kind, in every format
zone = 'Europe/Istanbul'; if ~exist(['/usr/share/zoneinfo/' zone], 'file'), zone = '+03:00'; end % Windows has no names of zones
v = struct(); v.s = "metin şğ 😀"; v.sa = ["a" "bcdefg"; "" missing]; v.se = strings(0, 3); v.dt = datetime(2024, 2, 29, 12, 30, [15.25; 16]); v.dz = datetime(2024, 7, 1, 'TimeZone', zone, 'Format', 'yyyy-MM-dd HH:mm z');
v.du = hours([1 2.5]); v.cd = calmonths(3) + caldays(2); v.ct = categorical({'b', 'a', '', 'b'}); v.co = categorical([1 3 2], 1:3, {'low', 'mid', 'high'}, 'Ordinal', true);
T = table([1; 2], ["x"; "y"], {3; 'z'}, datetime(2020, 1, [1; 2]), 'VariableNames', {'num', 'str', 'any', 'when'}, 'RowNames', {'r1', 'r2'}); T.Properties.Description = 'about'; T.Properties.VariableUnits = {'m', '', '', ''}; v.tb = T;
v.tt = timetable(seconds([1; 2; 3]), [4; 5; 6], 'VariableNames', {'v'}); v.p = Savedpoint(7); v.pa = [Savedpoint(1), Savedpoint(2); Savedpoint(3), Savedpoint(4)]; v.e = Savedcolor.Green; v.ea = [Savedcolor.Blue, Savedcolor.Red, Savedcolor.Blue]; v.o = Savedother; v.o.v = 4;
v.c = {"in a cell", {datetime(2000, 1, 1)}, struct('deep', "er")}; v.i = uint64([1 2 3]); v.n = 5; v.tf = tf([1 2], [1 3 4]);
for f = {'-v7.3', '-v7'}
    save(F('v.mat'), '-struct', 'v', f{1}); w = load(F('v.mat'));
    assert(isequal(sort(fieldnames(w)), sort(fieldnames(v))))
    for k = setdiff(fieldnames(v), {'sa', 'ct', 'tf'})', a = v.(k{1}); b = w.(k{1}); assert(strcmp(class(a), class(b)) && isequal(size(a), size(b)) && isequal(a, b), [f{1} ' ' k{1}]), end
    assert(isequaln(w.sa, v.sa) && isequal(ismissing(w.sa), [0 0; 0 1]) && isequal(categories(w.ct), {'a'; 'b'}) && isequal(isundefined(w.ct), logical([0 0 1 0])) && isordinal(w.co) && w.co(1) < w.co(2))
    assert(strcmp(char(w.dz), char(v.dz)) && strcmp(w.dz.TimeZone, zone) && isequal(w.tb.Properties.RowNames, {'r1'; 'r2'}) && strcmp(w.tb.Properties.Description, 'about') && isequal(w.tb.Properties.VariableUnits, {'m', '', '', ''}))
    assert(isequal(w.tt.v, [4; 5; 6]) && isequal(w.tt.Properties.RowTimes, seconds([1; 2; 3])) && w.p.twice == 14 && isequal([w.pa.x], [1 3 2 4]) && w.ea(3) == Savedcolor.Blue && w.o.v == 4 && dcgain(w.tf) == 0.5)
end
% --- handles stay one object, even in a ring
a = Savednode('a'); b = Savednode('b'); a.next = b; b.next = a; m = containers.Map({'k', 'l'}, {1, "two"}); m2 = m; mn = containers.Map([3 1], [30 10]); me = containers.Map();
for f = {'-v7.3', '-v7'}
    save(F('h.mat'), 'a', 'b', 'm', 'm2', 'mn', 'me', f{1}); w = load(F('h.mat')); assert(w.a.next == w.b && w.b.next == w.a && strcmp(w.a.next.next.name, 'a') && w.a ~= a)
    w.m('new') = 5; assert(isKey(w.m2, 'new') && ~isKey(m, 'new') && strcmp(w.m('l'), "two") && w.mn(1) == 10 && isequal(w.mn.keys, {1, 3}) && w.me.Count == 0 && strcmp(w.m.KeyType, 'char'))
end
% --- function handles with their variables
k = 3; g = @(x) x.^2 + k; h = @(x) g(x) * 2; s = @cos; q = {@(a, b) a + b, "t"};
for f = {'-v7.3', '-v7'}
    save(F('f.mat'), 'g', 'h', 's', 'q', f{1}); w = load(F('f.mat')); assert(w.g(2) == 7 && w.h(2) == 14 && w.s(0) == 1 && w.q{1}(1, 2) == 3 && strcmp(func2str(w.g), func2str(g)))
end
% --- symbolic values
syms x y real; u = [x^2 + sin(y)/3, exp(x*1i); sym(1)/3, sqrt(sym(2))]; save(F('s.mat'), 'u'); w = load(F('s.mat')); assert(isa(w.u, 'sym') && isequal(size(w.u), [2 2]) && all(all(isAlways(w.u == u))))
% --- classes that are gone, appending, whole workspace variables
p = Savedpoint(9); n = 1; save(F('g.mat'), 'p', 'n'); s1 = "more"; save(F('g.mat'), 's1', '-append'); w = load(F('g.mat')); assert(w.p.x == 9 && w.s1 == "more" && w.n == 1)
b = fopen(F('g.mat')); by = fread(b, Inf, '*uint8')'; fclose(b); by = uint8(strrep(char(by), 'Savedpoint', 'Savedghost')); b = fopen(F('g2.mat'), 'w'); fwrite(b, by); fclose(b); w = load(F('g2.mat')); assert(isstruct(w.p) && w.p.x == 9 && contains(lastwarn, 'Savedghost'))
% damaged files give errors, never a crash
rng(1); bad = 0; for t = 1:300, z = by; i = randi([129 numel(z)], 1, 3); z(i) = randi([0 255], 1, 3); b = fopen(F('d.mat'), 'w'); fwrite(b, z); fclose(b); try, load(F('d.mat')); catch e, bad = bad + 1; end, end, assert(bad > 0)
% --- version 4
A = [1 2; 3 4] + 1i; t = 'text'; sp = sparse([1 3 2], [1 1 4], [5 6 7], 3, 5); r = pi; save(F('4.mat'), 'A', 't', 'sp', 'r', '-v4'); w = load(F('4.mat')); assert(isequal(w.A, A) && strcmp(w.t, 'text') && ischar(w.t) && issparse(w.sp) && isequal(w.sp, sp) && w.r == pi)
c = {1}; save(F('4.mat'), 'c', 'r', '-v4'); assert(contains(lastwarn, '''c''') && isequal(fieldnames(load(F('4.mat'))), {'r'}))
b = fopen(F('be.mat'), 'w'); fwrite(b, [1030 2 2 0 2], 'uint32', 0, 'ieee-be'); fwrite(b, ['q' 0]); fwrite(b, [1 -2 3 4], 'int16', 0, 'ieee-be'); fclose(b); w = load(F('be.mat')); assert(isequal(w.q, [1 3; -2 4]))
% --- bytes
b = fopen(F('b.bin'), 'w'); assert(fwrite(b, 1:5) == 5); fwrite(b, [pi -1], 'double'); fwrite(b, 'abc'); fwrite(b, [300 -5], 'int8'); assert(ftell(b) == 26); fclose(b);
b = fopen(F('b.bin')); assert(isequal(fread(b, [2 2]), [1 3; 2 4])); fread(b, 1); [z, c] = fread(b, 5, 'double', 0); fseek(b, 5, 'bof'); z = fread(b, 2, 'double'); assert(isequal(z, [pi; -1]) && strcmp(fread(b, 3, 'uint8=>char')', 'abc') && isequal(fread(b, Inf, '*int8'), int8([127; -5])) && isa(fread(b, 1, '*int8'), 'int8'))
assert(fseek(b, 100, 'bof') == -1 && fseek(b, -2, 'eof') == 0 && ftell(b) == 24 && fread(b, 1, 'int8') == 127); frewind(b); assert(isequal(fread(b, 2, 'uint8', 1), [1; 3])); fclose(b);
rmpath(d); rmdir(d, 's')
