% File input and output in a temporary folder.
d = tempname; mkdir(d); old = cd(d);
f = fopen('a.txt', 'w'); fprintf(f, 'x %d\n', 1:3); fclose(f);
assert(strcmp(fileread('a.txt'), sprintf('x %d\n', 1:3)))
f = fopen('a.txt'); n = 0; while true, l = fgetl(f); if ~ischar(l), break, end, n = n + 1; end, fclose(f); assert(n == 3)
f = fopen('a.txt', 'a'); fprintf(f, 'end'); fclose(f); assert(endsWith(fileread('a.txt'), 'end'))
assert(fopen('missing.txt') == -1)
writematrix([1 2; 3 4.5], 'm.csv'); assert(isequal(readmatrix('m.csv'), [1 2; 3 4.5]) && isequal(csvread('m.csv'), [1 2; 3 4.5]))
assert(isequal(sscanf('3 4 5', '%d')', 3:5) && isequal(sscanf('1,2', '%d,%d'), [1; 2]))

a = magic(3); b = 'metin şğ'; c = {1, 'x'; [], {2}}; s = struct('p', {1, 2}); l = [true false]; u = uint8([1 255]); z = 1 + 2i; e = []; w = single(1.5); g = rand(2, 2, 2); i = int32(-7);
save('t.mat');
keep = {a, b, c, s, l, u, z, e, w, g, i};
clear a b c s l u z e w g i
load t.mat
assert(isequal(keep, {a, b, c, s, l, u, z, e, w, g, i}) && islogical(l) && isa(u, 'uint8') && isa(w, 'single') && isa(i, 'int32') && ischar(b))
save('t2.mat', 'a', 'b'); q = load('t2.mat'); assert(isequal(sort(fieldnames(q)), {'a'; 'b'}))

% A function file on the path, and a script sharing the workspace
f = fopen('twice.m', 'w'); fprintf(f, 'function y = twice(x)\ny = helper(x) * 2;\nend\nfunction y = helper(x)\ny = x;\nend\n'); fclose(f);
f = fopen('setv.m', 'w'); fprintf(f, 'v = twice(21);\n'); fclose(f);
tmp = cd('.'); setv; assert(v == 42 && exist('twice') == 2)
plot(1:3); saveas(gcf, 'p.svg'); saveas(gcf, 'p.png'); assert(contains(fileread('p.svg'), '<svg') && exist('p.png', 'file') == 2)
if ispc
    [p, nme] = fileparts('C:\x\y.m'); assert(strcmp(p, 'C:\x') && strcmp(nme, 'y') && strcmp(fileparts('C:\y.m'), 'C:\'))
    assert(strcmp(fullfile('C:\x\', '\y'), 'C:\x\y') && strcmp(pathsep, ';'))
end
assert(strcmp(fullfile('a/', '/b'), 'a/b') && strcmp(fileparts('/a'), '/'))
[p, nme, x] = fileparts('/a/b/c.txt'); assert(strcmp(p, '/a/b') && strcmp(nme, 'c') && strcmp(x, '.txt') && strcmp(fullfile('a', 'b.m'), ['a' filesep 'b.m']))
assert(isfile('t.mat') && isfolder(d) && numel(dir('*.mat')) == 2)
delete('t.mat'); assert(~isfile('t.mat'))
writelines(["a b"; "50% \n"], 'l.txt', 'LineEnding', '\n'); writelines('last', 'l.txt', 'WriteMode', 'append', 'LineEnding', "\n");
assert(isequal(fileread('l.txt'), sprintf('a b\n50%% \\n\nlast\n')) && isequal(readlines('l.txt'), ["a b"; "50% \n"; "last"; ""]))
cd(old); rmdir(d, 's'); assert(~isfolder(d))
% --- a program and its argument in quotes
if ispc, c = ['"' getenv('SystemRoot') '\System32\cmd.exe" /C "echo one  two"']; else, c = '"/bin/echo" "one  two"'; end
[q, t] = system(c); assert(q == 0 && strcmp(strtrim(t), 'one  two'), '%s', t);
