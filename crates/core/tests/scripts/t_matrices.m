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

% Complex linear algebra: reconstruction and unitarity
rng(3); unitary = @(Q) near(Q' * Q, eye(size(Q, 2))); real_diag = @(R) isreal(diag(R(:, 1:min(size(R)))));
for d = [5 3; 3 5; 4 4; 1 4; 4 1]'
    A = randn(d') + 1i * randn(d'); m = d(1); n = d(2); k = min(d);
    [U, S, V] = svd(A); assert(near(U * S * V', A) && unitary(U) && unitary(V) && isequal(size(S), [m n]) && isreal(S))
    [U, S, V] = svd(A, 'econ'); assert(near(U * S * V', A) && isequal(size(U), [m k]) && isequal(size(V), [n k]) && near(svd(A), diag(S)))
    [U, S, V] = svd(A, 0); assert(near(U * S * V', A) && size(V, 2) == n)
    [Q, R] = qr(A); assert(near(Q * R, A) && unitary(Q) && near(triu(R), R) && isequal(size(Q), [m m]) && real_diag(R))
    [Q, R] = qr(A, 0); assert(near(Q * R, A) && unitary(Q) && isequal(size(R), [k n]))
    [Q, R, P] = qr(A); assert(near(Q * R, A * P) && unitary(Q) && issorted(-abs(diag(R(:, 1:k)))))
    [Q, R, p] = qr(A, 0); assert(near(Q * R, A(:, p)))
    [Q, R, P] = qr(A, 'econ'); assert(near(Q * R, A * P) && isequal(size(P), [n n]))
    X = pinv(A); assert(near(A * X * A, A) && near(X * A * X, X) && near((A * X)', A * X) && near((X * A)', X * A))
    b = randn(m, 2) + 1i * randn(m, 2); x = A \ b; assert(near(A' * (A * x - b), zeros(n, 2)) && nnz(x(:, 1)) <= k)
    [L, U, P] = lu(A); assert(near(L * U, P * A))
end
A = randn(4) + 1i * randn(4); H = A * A';
assert(near(A * inv(A), eye(4)) && near(det(A), prod(eig(A))) && near(A \ (A * [1; 2i; 3; 4]), [1; 2i; 3; 4]) && near([1i 2 3 4] * A / A, [1i 2 3 4]))
R = chol(H); assert(near(R' * R, H) && near(triu(R), R) && real_diag(R)); L = chol(H, 'lower'); assert(near(L * L', H))
[~, p] = chol(H - 100 * eye(4)); assert(p == 1)
[V, D] = eig(H); assert(near(H * V, V * D) && unitary(V) && isreal(D) && issorted(diag(D)))
[V, D] = eig(A); assert(near(A * V, V * D) && near(vecnorm(V), ones(1, 4)))
B = (randn(5, 2) + 1i * randn(5, 2)) * (randn(2, 4) + 1i * randn(2, 4));
assert(rank(B) == 2 && near(B * null(B), zeros(5, 2)) && unitary(null(B)) && unitary(orth(B)) && near(orth(B) * orth(B)' * B, B))
[U, S, V] = svd(B); assert(near(U * S * V', B) && unitary(U) && unitary(V))
assert(near(rref([1i 1; 2 -2i]), [1 -1i; 0 0]) && trace([1i 2; 3 1]) == 1 + 1i && near(vecnorm([3i; 4]), 5) && isequal(cross([1i 0 0], [0 1 0]), [0 0 1i]))
assert(near(norm([1 1i; 0 1]), (1 + sqrt(5)) / 2) && near(cond([2i 0; 0 1]), 2) && near(expm(1i * pi * eye(2)), -eye(2)))

% Least squares and QR of tall and wide matrices, real and complex.
rng(3); for k = 1:4, m = [7 4 7 4]; n = [4 7 4 7]; A = randn(m(k), n(k)); if k > 2, A = A + 1i * randn(size(A)); end, b = randn(m(k), 2) + (k > 2) * 1i;
    [Q, R] = qr(A); assert(norm(Q * R - A) < 1e-13 && norm(Q' * Q - eye(m(k))) < 1e-13 && isequal(size(Q), m(k) * [1 1])); [Q, R, P] = qr(A, 0); assert(norm(Q * R - A(:, P)) < 1e-13 && norm(Q' * Q - eye(size(Q, 2))) < 1e-13)
    x = A \ b; if m(k) > n(k), assert(norm(A' * (A * x - b)) < 1e-12 && norm(x - pinv(A) * b) < 1e-12); else, assert(norm(A * x - b) < 1e-12 && nnz(any(x == 0, 2)) == n(k) - m(k)); end, end
x = (1:200000)' / 200000; near = [ones(size(x)), x, x.^2] \ (1 + 2 * x - 3 * x.^2); assert(norm(near - [1; 2; -3]) < 1e-9)
assert(norm([1; 1i; 0] \ [1; 1i; 5] - 1) < 1e-14 && norm([1; 2] \ [1i; 2i] - 1i) < 1e-14)
[p, q, r, s] = ndgrid(1:2, 3:5, int8([7 9]), 4); assert(isequal(size(p), [2 3 2]) && p(2, 1, 1) == 2 && q(1, 3, 2) == 5 && r(2, 2, 2) == 9 && isa(r, 'int8') && all(s(:) == 4)); [p, q, r] = ndgrid(1:3); assert(isequal(size(r), [3 3 3]) && isequal(q, permute(p, [2 1 3])))
