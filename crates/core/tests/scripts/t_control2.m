% Frequency response data, connections, H2 and H-infinity design, and system identification.
near = @(a, b, t) assert(norm(a(:) - b(:)) <= t * (1 + norm(b(:))), sprintf('%g is not %g', a(1), b(1)));
% --- connections by name and by number
G = tf(1, [1 1]); G.InputName = 'u'; G.OutputName = 'y'; C = tf([2 1], [1 0]); C.InputName = 'e'; C.OutputName = 'u';
T = connect(G, C, sumblk('e = r - y'), 'r', {'y', 'u'}); w = [0.1 1 10];
near(squeeze(freqresp(T(1, 1), w)), squeeze(freqresp(feedback(G * C, 1), w)), 1e-10);
near(squeeze(freqresp(T(2, 1), w)), squeeze(freqresp(feedback(C, G), w)), 1e-10);
S = sumblk('v = a + b - c', 2); assert(isequal(size(S), [2 6])); near(S.D, [eye(2), eye(2), -eye(2)], 0); assert(strcmp(S.InputName{2}, 'a(2)'));
near(pole(connect(append(G, C), [1 2; 2 -1], 2, 1)), pole(feedback(G * C, 1)), 1e-9);
try, connect(G, C, 'q', 'y'); error('x:y', 'no'); catch e, assert(contains(e.message, '"q"')); end
try, sumblk('e = r *'); error('x:y', 'no'); catch e, assert(contains(e.message, 'sum')); end
P = ss([0 1; -1 -1], [0; 1], [1 0], 0); near(pole(lft(ss(P.A, [P.B P.B], [P.C; P.C], 0), ss(-2))), eig(P.A - 2 * P.B * P.C), 1e-10);
% --- frequency response data
w = logspace(-2, 2, 200)'; L = tf(10, conv([1 1], [0.1 1])) * tf(1, [0.5 1]); F = frd(L, w); assert(isequal(size(F), [1 1]) && isa(F, 'frd'));
[m, p] = bode(F); [m2, p2] = bode(L, w); near(m, m2, 1e-12); near(p, p2, 1e-9);
near(squeeze(feedback(F, 1).ResponseData), squeeze(freqresp(feedback(L, 1), w)), 1e-10); near(squeeze((F * G + 2).ResponseData), squeeze(freqresp(L * G + 2, w)), 1e-10); near(squeeze((1 / F).ResponseData), 1 ./ squeeze(freqresp(L, w)), 1e-10);
[g, q, wg, wq] = margin(F); [g2, q2, wg2, wq2] = margin(L); near([g q wg wq], [g2 q2 wg2 wq2], 2e-3); [re, im] = nyquist(F); near(re(:) + 1i * im(:), squeeze(freqresp(L, w)), 1e-10);
near(norm(feedback(F, 1), Inf), norm(feedback(L, 1), Inf), 1e-2); M = frd(cat(3, [1 2; 3 4], [2 0; 0 1]), [1 2]); near((M * inv(M)).ResponseData(:, :, 1), eye(2), 1e-12);
try, step(F); error('x:y', 'no'); catch e, assert(contains(e.message, 'frd')); end
% --- LQG against the Riccati equations, separation of the poles
A = [0 1; 2 -1]; B = [0; 1]; C = [1 0]; Q = diag([3 1]); R = 0.5; W = 0.2 * eye(2); V = 0.1; P = ss(A, B, C, 0);
K = lqg(P, blkdiag(Q, R), blkdiag(W, V)); k = lqr(A, B, Q, R); l = lqr(A', C', W, V)'; cl = feedback(P, K, 1); near(sort(real(pole(cl))), sort(real([eig(A - B * k); eig(A - l * C)])), 1e-8);
kest = kalman(ss(A, [B eye(2)], C, [0 0 0]), W, V); near(squeeze(freqresp(lqgreg(kest, k), 2)), squeeze(freqresp(K, 2)), 1e-9);
Ks = lqg(P, blkdiag(Q, R), blkdiag(W, V), 4); Ks.InputName = {'r', 'y'}; Ks.OutputName = 'u'; P.InputName = 'u'; P.OutputName = 'y'; T = connect(P, Ks, 'r', 'y'); near(dcgain(T), 1, 1e-9); assert(isstable(T));
% --- H2: the closed loop has the optimal cost; H-infinity: a case with a known bound
P = ss(A, [sqrtm(W), zeros(2, 1), B], [sqrtm(Q); 0 0; C], [zeros(2, 4); 0 0 0 sqrt(R); 0 0 sqrt(V) 0]);
[K2, CL, gam] = h2syn(P, 1, 1); near(squeeze(freqresp(K2, 1.5)), squeeze(freqresp(K, 1.5)), 1e-7); X = care(A, B, Q, R); Y = care(A', C', W, V); near(gam ^ 2, trace(X * W) + trace(k * Y * k' * R), 1e-7);
[Ki, CL, gi] = hinfsyn(P, 1, 1); assert(isstable(CL) && abs(hinfnorm(CL) - gi) < 1e-6 * gi && gi <= hinfnorm(lft(P, K2)) * 1.01);
% mixed sensitivity of an integrator: any larger bound also has a controller, a smaller one has none
G = tf(1, [1 1]); W1 = tf([0.5 1], [1 0.01]); W2 = tf(0.1); [K, CL, gm] = mixsyn(G, W1, W2, []); s = feedback(1, G * K); near(norm([W1 * s; W2 * K * s], Inf), gm, 1e-3); assert(isstable(CL)); [~, ~, g0] = hinfsyn(augw(G, W1, W2), 1, 1, 0.9 * gm); assert(isinf(g0));
% with a zero z = 1 on the right, the least norm of W1 S is |W1(z)|
G = tf([-1 1], [1 2]); [~, CL, gm] = mixsyn(G, tf(1, [1 0.1]), tf(1e-4), [], 'TolGam', 1e-4); near(gm, 1 / 1.1, 2e-3); [K, CL, gd] = hinfsyn(c2d(augw(G, tf(1, [1 0.1]), tf(1e-2)), 0.1, 'tustin'), 1, 1); near(gd, 1 / 1.1, 0.03); assert(K.Ts == 0.1 && isstable(CL));
try, hinfsyn(ss(1, [1 0], [1; 0], [0 1; 1 0]), 1, 1); error('x:y', 'no'); catch e, assert(contains(e.message, 'stabilizes')); end
[n, wp] = getPeakGain(tf(1, [1 0.2 1])); near([n wp], [1 / (0.2 * sqrt(1 - 0.01)), sqrt(1 - 0.02)], 1e-6); near(getPeakGain(tf(1, [1 0.2 1]), 0.01, [2 5]), 1 / sqrt(9 + 0.16), 1e-6); assert(isinf(hinfnorm(tf(1, [1 -1]))));
% --- identification: exact parameters without noise, close ones with noise
rng(1); u = idinput(1000, 'prbs'); assert(isequal(unique(u)', [-1 1])); e = 0.1 * randn(1000, 1); a = [1 -1.5 0.7]; b = [0 1 0.5];
z = iddata(filter(b, a, u), u, 0.1); assert(isequal(size(z), [1000 1 1]) && size(z(1:500).y, 1) == 500);
m = arx(z, [2 2 1]); near([m.A m.B], [a b], 1e-8); assert(m.Ts == 0.1); m = oe(z, [2 2 1]); near([m.B m.F], [b a], 1e-7);
z = iddata(filter(b, a, u) + filter([1 -0.6], a, e), u, 0.1); m = armax(z, [2 2 1 1]); near([m.A m.B], [a b], 0.02); near(m.C, [1 -0.6], 0.05); near(m.NoiseVariance, 0.01, 0.002);
E = e - mean(e); d = 5; near(m.Report.Fit.FPE, m.Report.Fit.MSE * (1 + d / 1000) / (1 - d / 1000), 1e-12); near(aic(m), log(m.Report.Fit.MSE) + 2 * d / 1000, 1e-12); assert(fpe(m) == m.Report.Fit.FPE);
[p, sd] = getpvec(m); assert(numel(p) == 5 && all(abs(p - [-1.5 0.7 1 0.5 -0.6]') < 4 * sd));
z = iddata(filter(b, a, u) + filter([1 0.4], [1 -0.8], e), u, 0.1); m = bj(z, [2 1 1 2 1]); near([m.B m.F], [b a], 0.02); near([m.C m.D], [1 0.4 1 -0.8], 0.08);
r = resid(z, m); near(var(r.y), 0.01, 0.002); [yp, fit] = compare(z, m); assert(fit > 85 && fit < 100); [~, f1] = compare(z, m, 1); assert(f1 > fit);
yp = predict(m, z, 1); near(yp.y, z.y - r.y, 1e-10); m = ar(filter(1, [1 -0.9 0.5], randn(3000, 1)), 2); near(m.A, [1 -0.9 0.5], 0.05); y = sim(idpoly(a, b), u); near(y, filter(b, a, u), 1e-12);
% k steps ahead: the state form and the polynomial form agree
m = idpoly([1 -0.8], [0 1], [1 0.3]); s = idss(0.8, 1, 1, 0, 1.1, 0, 1); q = randn(60, 1); v = randn(60, 1); for k = [1 2 5], near(predict(m, [q v], k), predict(s, [q v], k), 1e-10); end
Gc = tf([2 3], [1 0.8 4]); t = (0:0.05:30)'; u = sign(sin(t) + 0.5 * randn(size(t))); y = lsim(Gc, u, t); z = iddata(y, u, 0.05); m = tfest(z, 2, 1); [n, d] = tfdata(tf(m), 'v'); near([n d], [0 2 3 1 0.8 4], 1e-5);
m = tfest(iddata(y + 0.05 * randn(size(y)), u, 0.05), 2); near(m.Denominator, [1 0.8 4], 0.02); near(freqresp(m, 1), freqresp(Gc, 1), 0.02);
m = n4sid(z, 2); near(sort(eig(m.A)), sort(pole(c2d(Gc, 0.05))), 1e-6); m = ssest(z, 1:4); assert(order(ss(m)) == 2 && m.Ts == 0); near(squeeze(freqresp(m, [0.5 2 5])), squeeze(freqresp(Gc, [0.5 2 5])), 1e-4); [~, f] = compare(z, m); near(f, 100, 1e-4);
H = ss([0.7 0.2; -0.1 0.5], [1 0; 0.3 1], [1 0; 0 1], 0, 1); u = randn(800, 2); y = lsim(H, u) + 0.05 * randn(800, 2); m = n4sid(iddata(y, u), 2); near(sort(eig(m.A)), sort(eig(H.A)), 0.05); near(dcgain(m), dcgain(H), 0.05);
g = spa(iddata(filter(1, [1 -0.5], u(:, 1)), u(:, 1)), 20, 1); near(g.ResponseData, 1 / (1 - 0.5 * exp(-1i)), 0.15); g = etfe(iddata(u(:, 1), u(:, 1))); near(g.ResponseData, ones(size(g.ResponseData)), 1e-9);
try, arx([1 2; 3 4], [1 1]); error('x:y', 'no'); catch e, assert(contains(e.message, '[na nb nk]')); end
disp(m); disp(idpoly(a, b)); disp(F); bode(F); compare(z, tfest(z, 2)); close all
