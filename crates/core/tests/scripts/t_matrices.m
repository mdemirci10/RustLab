% Indexing, shapes, classes and linear algebra.
near = @(a, b) isequal(size(a), size(b)) && all(abs(a(:) - b(:)) < 1e-9);
a = magic(4);
assert(isequal(a(2, :), [5 11 10 8]) && isequal(a(:, 2)', [2 11 7 14]))
assert(isequal(size(a(:)), [16 1]) && isequal(size(a(:)'), [1 16]))
b = a; b(:, 2) = []; assert(isequal(size(b), [4 3]) && isequal(size(a), [4 4]))
b = 1:5; b(b > 3) = 0; assert(isequal(b, [1 2 3 0 0]))
c = zeros(2, 2); c(:) = 1:4; assert(isequal(c, [1 3; 2 4]))
c(3, 3) = 9; assert(isequal(size(c), [3 3]) && c(3, 1) == 0)
d = eye(3); d(2, :) = [7 8 9]; assert(isequal(d(2, :), 7:9))
assert(isequal(size(ones(2, 3, 4)), [2 3 4]) && isequal(size(ones(2, 3, 4), 3), 4))
e = reshape(1:24, 2, 3, 4); assert(e(2, 3, 4) == 24 && isequal(squeeze(e(1, 2, :))', [3 9 15 21]))
assert(isequal(size(permute(e, [3 1 2])), [4 2 3]) && isequal(sum(e, 3), sum(e, 3)))
assert(isequal([1 2 3] + [10; 20], [11 12 13; 21 22 23]))
assert(isequal(size(zeros(0, 3)), [0 3]) && isequal(sum(zeros(0, 3)), [0 0 0]) && prod([]) == 1)
assert(isempty(max([])) && isequal([[], 1], 1))

% Integer and logical arithmetic
assert(uint8(200) + 100 == 255 && isa(uint8(1) + 1, 'uint8') && uint8(3) - 5 == 0)
assert(int32(7) / 2 == 4 && int8(-100) * 2 == -128 && uint8(2.5) == 3)
assert(isa(true + true, 'double') && isa(single(1) + 1, 'single') && isa('a' + 1, 'double'))
assert(isa([int8(1) 2.7], 'int8') && isequal([int8(1) 2.7], int8([1 3])))
assert(ischar(['a' 66]) && strcmp(['a' 66], 'aB'))
assert(mod(-7, 3) == 2 && rem(-7, 3) == -1 && mod(5, 0) == 5 && mod(5.5, 2) == 1.5)

% Reductions and searching
[m, i] = max([3 9 9]); assert(m == 9 && i == 2)
assert(isequal(max([1 NaN 3]), 3) && isequal(min([4 2; 1 3]), [1 2]) && max([1 2; 3 4], [], 'all') == 4)
assert(isequal(cumsum([1 2; 3 4], 2), [1 3; 3 7]) && isequal(diff([1 4 9]), [3 5]))
[r, c] = find([0 1; 1 0]); assert(isequal([r c], [2 1; 1 2]))
[s, k] = sort([3 1 2]); assert(isequal(s, 1:3) && isequal(k, [2 3 1]))
[u, ia, ic] = unique([5 5 2]); assert(isequal(u, [2 5]) && isequal(u(ic), [5 5 2]))
assert(isequal(sortrows([3 1; 1 2; 1 1]), [1 1; 1 2; 3 1]))
assert(any([0 0 1]) && ~all([1 0]) && isequal(any([0 1; 0 0]), logical([0 1])))
assert(near(mean([1 2; 3 4]), [2 3]) && near(std([2 4 4 4 5 5 7 9]), sqrt(32 / 7)) && median([4 1 3 2]) == 2.5)
assert(isequal(accumarray([1; 2; 1], [10; 20; 30]), [40; 20]) && isequal(histcounts([1 2 2 5], [0 2 4 6]), [1 2 1]))
assert(isequal(circshift(1:5, 2), [4 5 1 2 3]) && isequal(kron([1 2], [1; 1]), [1 2; 1 2]))
assert(isequal(triu(magic(3)), [8 1 6; 0 5 7; 0 0 2]) && isequal(rot90([1 2; 3 4]), [2 4; 1 3]))

% Linear algebra: check the defining property of each factorisation
A = [4 -2 1; 3 6 -4; 2 1 8]; S = A + A';
assert(near(A * inv(A), eye(3)) && near(A \ (A * [1; 2; 3]), [1; 2; 3]) && near([1 2 3] * A / A, [1 2 3]))
[L, U, P] = lu(A); assert(near(L * U, P * A) && near(tril(L), L) && near(triu(U), U))
[Q, R] = qr(A); assert(near(Q * R, A) && near(Q' * Q, eye(3)))
[V, D] = eig(S); assert(near(S * V, V * D) && issorted(diag(D)))
[V, D] = eig(A); assert(near(A * V, V * D))
assert(near(sort(real(eig([0 1; -1 0]))), [0; 0]) && near(sort(imag(eig([0 1; -1 0]))), [-1; 1]))
[W, T, X] = svd([1 2; 3 4; 5 6]); assert(near(W * T * X', [1 2; 3 4; 5 6]) && isequal(size(W), [3 3]))
R = chol(S' * S + eye(3)); assert(near(R' * R, S' * S + eye(3)))
assert(near(det(A), 263) && rank(magic(4)) == 3 && trace(A) == 18 && near(expm(zeros(2)), eye(2)))
assert(near(expm([0 1; 0 0]), [1 1; 0 1]) && near(sqrtm([4 0; 0 9]), [2 0; 0 3]) && near(A ^ 3, A * A * A) && near(A ^ -1, inv(A)))
assert(near([1 1; 1 2; 1 3] \ [1; 2; 2], [2 / 3; 0.5]) && near(pinv([1 2; 2 4]), [1 2; 2 4] / 25))
assert(near(norm([3 4]), 5) && near(norm([1 2; 3 4], 'fro'), sqrt(30)) && norm([1 2; 3 4], 1) == 6 && norm([1 2; 3 4], inf) == 7)
z = [1 + 2i, 3]; assert(isequal(z', [1 - 2i; 3]) && isequal(z.', [1 + 2i; 3]) && near(abs(3 + 4i), 5) && isreal(1i * 1i))
