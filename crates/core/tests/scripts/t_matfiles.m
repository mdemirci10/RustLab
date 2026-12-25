% MAT-files of version 7.3 and level 5, and other HDF5 files.
fx = fullfile(getenv('CARGO_MANIFEST_DIR'), 'tests', 'fixtures'); % set by cargo
d = tempname; mkdir(d); F = @(n) fullfile(d, n); % other scripts change the current folder at the same time

% Everything that can be stored comes back from both formats
v.num = magic(4); v.nd = reshape(1:24, 2, 3, 4); v.z = [1 + 2i, 3; 4 5]; v.zs = single(1 - 2i); v.nan = [NaN -Inf 0];
for c = {'single', 'int8', 'uint8', 'int16', 'uint16', 'int32', 'uint32', 'int64', 'uint64', 'logical'}, v.(c{1}) = cast([0 1; 1 100], c{1}); end
v.text = 'metin şğ'; v.emoji = 'a😀b'; v.lines = ['ab'; 'cd']; v.notext = '';
v.empty = []; v.thin = zeros(0, 3); v.nocell = {}; v.nostruct = struct('a', {}, 'b', {}); v.none = false(0, 1);
v.cells = {1, 'x'; [], {2, {}, {'deep', {true}}}}; v.many = num2cell(1:300);
v.arr = struct('p', {1, 'two', {3}}, 'q', 4); v.nested = struct('zeta', 1, 'alpha', struct('beta', {{1, 2}}));
for k = 1:90, v.wide.(sprintf('f%d', k)) = k; end
v.sp = sparse([1 3 2], [1 1 4], [5 6 7], 3, 5); v.spl = sparse([true false; false true]); v.sp0 = sparse(3, 2); v.spz = sparse([0 1i; 2 0]);
for f = {'-v7.3', '-v7', '-v6'}
    save(F('t.mat'), '-struct', 'v', f{1});
    w = load(F('t.mat'));
    assert(isequal(sort(fieldnames(w)), sort(fieldnames(v))))
    for k = fieldnames(v)'
        a = v.(k{1}); b = w.(k{1});
        assert(isequaln(a, b) && strcmp(class(a), class(b)) && isequal(size(a), size(b)) && issparse(a) == issparse(b), k{1})
    end
    assert(isequal(fieldnames(w.nested), {'zeta'; 'alpha'}) && isequal(fieldnames(w.nostruct), {'a'; 'b'}) && isequal(fieldnames(w.wide), fieldnames(v.wide)))
end

% Options: a selection, adding to a file, strings become text
x = 1; y = 'why'; s = "text"; t = ["a" "b"]; h = @sin;
save(F('o.mat'), 'x', 's', 't', '-v7.3'); save(F('o.mat'), 'y', '-append'); x = 2; save(F('o.mat'), 'x', '-append');
w = load(F('o.mat')); assert(w.x == 2 && strcmp(w.y, 'why') && strcmp(w.s, 'text') && ischar(w.s) && isequal(w.t, {'a', 'b'}))
w = load(F('o.mat'), 'y'); assert(isequal(fieldnames(w), {'y'}))
f = fopen(F('o.mat')); l = fread_head(f); fclose(f); assert(startsWith(l, 'MATLAB 7.3 MAT-file'))
save(F('h.mat'), 'h', 'x', '-v7.3'); assert(contains(lastwarn, '''h''')); assert(isequal(fieldnames(load(F('h.mat'))), {'x'}))

% The layout MATLAB writes, made with h5py: compressed chunks, references, compounds
w = load(fullfile(fx, 'mat73.mat'));
assert(isequal(w.a, reshape(1:35, 7, 5)') && isequal(w.z, complex(reshape(0:11, 4, 3)', -reshape(0:11, 4, 3)')))
for c = {'int8', 'uint8', 'int16', 'uint16', 'int32', 'uint32', 'int64', 'uint64'}
    q = w.(c{1}); assert(isa(q, c{1}) && isequal(double(q([1 3 4 5 6])), [1 2 5 100 6]) && q(2) == fix(double(intmin(c{1})) / 2))
end
assert(isa(w.single, 'single') && isequal(w.single, [1.5 -2.5]) && strcmp(w.text, 'metin şğ') && islogical(w.flags) && isequal(w.flags, logical(eye(2))))
assert(isequal(size(w.none), [0 3]) && iscell(w.nocell) && isempty(w.nocell) && isequal(size(w.nostruct), [1 0]) && isequal(fieldnames(w.nostruct), {'one'; 'two'}))
assert(isequal(w.cells, {[1 2], 'two', {'two', [1 2]}; [], {'two', [1 2]}, [1 2]}))
assert(isequal(fieldnames(w.s), {'zeta'; 'alpha'; 'list'}) && w.s.zeta == 26 && strcmp(w.s.alpha, 'first'))
assert(isequal(w.s.list, struct('n', {[1 2], [], 'two'}, 't', {'two', {'two', [1 2]}, [1 2]})))
assert(issparse(w.sp) && isequal(full(w.sp), [5 0 0; 0 0 7; 0 0 0; 6 0 0]) && islogical(w.spnone) && isequal(size(w.spnone), [2 2]) && nnz(w.spnone) == 0)
assert(~isfield(w, 'handle') && ~isfield(w, 'str') && contains(lastwarn, 'only in MATLAB'))

% Files of other programs: new-style groups, every kind of chunk index, odd types
n = fullfile(fx, 'new.h5'); r = @(p) h5read(n, p); x = int32(reshape(0:59, 10, 6));
for k = {'single_chunk', 'fixed', 'tree', 'implicit', 'compact'}, assert(isequal(r(['/' k{1}]), x) && isa(r(['/' k{1}]), 'int32'), k{1}), end
assert(isequal(r('/paged'), uint8(mod(0:1099, 256)')) && isequal(r('/filled'), single([7 7 7 7; 7 7 7 7; 7 7 1 1; 7 7 1 1])))
assert(isequal(r('/big_endian'), int16([1; -2; 300])) && isequal(r('/bool'), [true; false]) && isequal(r('/complex'), [1 + 2i; 3 - 4i]) && r('/scalar') == 2.5)
q = r('/half'); assert(isequal(q(1:3), single([1.5; -0.25; Inf])) && abs(q(4) - 6e-8) < 1e-9 && isequal(r('/committed'), [1; 2]))
assert(isequal(r('/grow'), int64(0:4)') && isequal(r('/grow2'), int32(reshape(0:799, 200, 4))))
assert(isequal(r('/fixed_text'), ["ab"; "cde"]) && r('/text') == "héllo" && isequal(r('/texts'), ["x"; ""; "yz"]) && isequal(r('/ragged'), {int32([1; 2; 3]); int32(4)}))
q = r('/table'); assert(isequal(q.id, int32([1; 3])) && isequal(q.v, [2.5; 4.5]) && isequal(q.s, ["p"; "qq"]) && isequal(q.w, single([1 3; 2 4])))
assert(r('/many/item059') == 59 && isequal(h5readatt(n, '/many', 'attr19'), int64(0:19)') && strcmp(h5readatt(n, '/many', 'unit'), 'm/s'))
assert(isequal(h5read(n, '/fixed', [2 3], [2 2]), x(2:3, 3:4)) && isequal(h5read(n, '/fixed', [1 2], [Inf 2], [4 3]), x(1:4:end, [2 5])))
i = h5info(n); assert(numel(i.Groups) == 1 && numel(i.Groups.Datasets) == 60 && any(strcmp({i.Datasets.Name}, 'half')))
fails = @(f, m) assert(contains(message(f), m), message(f));
fails(@() r('/nothing'), 'does not exist'); fails(@() r('/many'), 'not a dataset'); fails(@() h5read(n, '/fixed', [9 1], [5 1]), 'outside')

% Writing HDF5 files
h5create(F('w.h5'), '/g/a', [3 4]); h5create(F('w.h5'), '/g/b', [1 5], 'Datatype', 'int16', 'FillValue', 7); h5create(F('w.h5'), '/c', 3, 'Datatype', 'single');
h5write(F('w.h5'), '/g/a', reshape(1:12, 3, 4)); h5write(F('w.h5'), '/g/b', [1 2], [1 4], [1 2]); h5writeatt(F('w.h5'), '/g/a', 'unit', 'm'); h5writeatt(F('w.h5'), '/', 'version', [1 2]); h5writeatt(F('w.h5'), '/g/a', 'unit', 'km');
assert(isequal(h5read(F('w.h5'), '/g/a'), reshape(1:12, 3, 4)) && isequal(h5read(F('w.h5'), '/g/b'), int16([7 7 7 1 2])) && isequal(h5read(F('w.h5'), '/c'), single([0; 0; 0])))
assert(strcmp(h5readatt(F('w.h5'), '/g/a', 'unit'), 'km') && isequal(h5readatt(F('w.h5'), '/', 'version'), [1; 2]))
fails(@() h5create(F('w.h5'), '/c', 3), 'already exists'); fails(@() h5write(F('w.h5'), '/c', [1 2]), 'size'); fails(@() h5write(F('w.h5'), '/d', 1), 'does not exist')
copyfile(n, F('n.h5')); h5write(F('n.h5'), '/fixed', x * 2); assert(isequal(h5read(F('n.h5'), '/fixed'), x * 2) && isequal(h5read(F('n.h5'), '/grow'), r('/grow')) && isequal(h5read(F('n.h5'), '/ragged'), r('/ragged')) && isequal(h5read(F('n.h5'), '/table'), r('/table')) && isequal(h5readatt(F('n.h5'), '/many', 'attr7'), h5readatt(n, '/many', 'attr7')))
% Files of older versions and other machines: big-endian, logical sparse as MATLAB labels it, a struct without fields
i4 = @(x) reshape(flipud(reshape(double(typecast(int32(x), 'uint8')), 4, [])), 1, []);
hd = [double('MATLAB 5.0 MAT-file'), 32 * ones(1, 105)];
put(F('be.mat'), [hd 1 0 'MI' i4([14 56 6 8 10 0 5 8 1 2]) 0 1 0 1 'b' 0 0 0 i4([3 4]) 1 2 0 3 0 0 0 0]); s = load(F('be.mat')); assert(isa(s.b, 'int16') && isequal(s.b, [258 3]))
le = @(x) double(typecast(int32(x), 'uint8'));
put(F('ls.mat'), [hd 0 1 'IM' le([14 96 6 8 5 + 512 2 5 8 2 2]) 1 0 1 0 'k' 0 0 0 le([5 8 0 1 5 12 0 1 2 0 9 2]) 1 1 0 0 0 0 0 0]); s = load(F('ls.mat')); assert(issparse(s.k) && islogical(s.k) && isequal(full(s.k), logical(eye(2))))
e = struct(); save(F('e.mat'), 'e'); s = load(F('e.mat')); assert(isstruct(s.e) && isempty(fieldnames(s.e)))
put(F('v4.mat'), [le([0 1 1 0 2]) 'a' 0 zeros(1, 8)]); try, load(F('v4.mat')); m = ''; catch q, m = q.message; end, assert(contains(m, 'version 4'))
rmdir(d, 's');

function l = fread_head(f)
l = fgetl(f);
end
function m = message(f)
m = '';
try, f(); catch e, m = e.message; end
end

function put(n, b)
f = fopen(n, 'w'); fprintf(f, '%c', b); fclose(f);
end
