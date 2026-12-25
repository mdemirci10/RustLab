% the running file can find itself
assert(strcmp(mfilename, 't_mex') && exist([mfilename('fullpath') '.m'], 'file') == 2)

% Functions written in C and C++, compiled with the compiler of the computer.
if mex('-setup') ~= 0, disp('No C compiler: MEX files are not tested.'), return, end
src = fullfile(fileparts(which('CounterApp')), '..', '..', 'fixtures', 'mex');
d = tempname; mkdir(d); addpath(d);
s = evalc('mex(fullfile(src, ''mx_scale.c''), ''-outdir'', d)'); assert(contains(s, 'successfully'))
assert(isequal(mx_scale(2, [1 2; 3 4]), [2 4; 6 8]) && isequal(mx_scale(3, [1+2i 5]), [3+6i 15]) && isequal(size(mx_scale(1, ones(2, 3, 4))), [2 3 4]))
assert(isempty(mx_scale(1, [])) && exist('mx_scale') == 3)
try, mx_scale(1); error('x'); catch e, assert(strcmp(e.identifier, 'mx_scale:nrhs') && strcmp(e.message, 'Two inputs required, not 1.')); end
try, mx_scale('a', 1); error('x'); catch e, assert(contains(e.message, 'must be a scalar')); end

mex(fullfile(src, 'mx_info.cpp'), '-outdir', d, '-output', 'describe_it', '-silent');
q = describe_it({1, 'abc', struct('a', {1 2}, 'b', int8(3)), @sin, "s", true});
assert(isequal(q.size, [1 6]) && isequal(cellfun(@(x) x.class, q.kids, 'UniformOutput', false), {'double', 'char', 'struct', 'function_handle', 'string', 'logical'}))
assert(numel(q.kids{3}.kids) == 4 && strcmp(q.kids{3}.kids{4}.class, 'int8'))

mex('-outdir', d, fullfile(src, 'mx_call.c'));
assert(isequal(mx_call('call', 'max', [3 9 4]), 9)); [m, k] = mx_call('call', @max, [3 9 4]); assert(m == 9 && k == 2)
f = @(x) mx_scale(x, x); assert(mx_call('call', f, 5) == 25)
g = mx_call('call', 'deal', @cos); assert(abs(g(0) - 1) < eps && isa(mx_call('call', 'deal', datetime(2020, 1, 1)), 'datetime'))
try, mx_call('call', 'error', 'some:id', 'Inner %d', 5); error('x'); catch e, assert(strcmp(e.identifier, 'some:id') && strcmp(e.message, 'Inner 5')); end
assert(strcmp(mx_call('trap'), 'Went wrong'))
s = evalc('mx_call(''print'')'); assert(contains(s, '3 items, printed') && contains(s, 'Warning: Careful 1.5'))
input_ = 41; mx_call('variables'); assert(output_ == 42 && input_ == 41 && evaluated_ == 4100)
mx_call('count'); assert(mx_call('count') == 2); clear mx_call, assert(mx_call('count') == 1)
[a, b] = mx_call('string', 'Merhaba dünya ğüş'); assert(strcmp(a, 'Merhaba dünya ğüş') && isequal(b, ['ab '; 'cde']))
[a, b, c, d1] = mx_call('types', true); assert(isa(a, 'int32') && isequal(a, int32([0 -1 -2])) && islogical(b) && b && isa(c, 'uint8') && c == 200 && isa(d1, 'single') && d1 == single(0.1))
try, x = mx_call('print'); error('x'); catch e, assert(strcmp(e.identifier, 'MATLAB:unassignedOutputs')); end

mex(fullfile(src, 'mx_sparse.c'), '-outdir', d); A = sparse([1 3], [2 3], [4 5], 3, 4);
B = mx_sparse(A, 2); assert(issparse(B) && isequal(full(B), 2 * full(A)))
mex('-R2018a', fullfile(src, 'mx_new.c'), '-outdir', d); assert(isequal(mx_new([1+2i 3-4i]), [1-2i 3+4i]))

% compiling again replaces the loaded function; mistakes are reported
w = fullfile(d, 'mx_ver.c'); h = '#include "mex.h"'; t = 'void mexFunction(int l, mxArray *p[], int r, const mxArray *q[]) { p[0] = mxCreateDoubleScalar(%d); }';
for k = 1:2, i = fopen(w, 'w'); fprintf(i, ['%s\n' t '\n'], h, k); fclose(i); mex(w, '-outdir', d); assert(mx_ver() == k); end
i = fopen(w, 'w'); fprintf(i, 'this is not C\n'); fclose(i);
try, mex(w, '-outdir', d); error('x'); catch e, assert(contains(e.message, 'mx_ver.c')); end
try, mex('nosuch.c'); error('x'); catch e, assert(contains(e.message, 'does not exist')); end
clear mex
rmpath(d); rmdir(d, 's');
