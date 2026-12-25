% Control systems against closed forms and values computed with scipy and python-control.
s = tf('s');
G = tf([1 2], [1 2 3]);
P = tf(4, [1 3 3 1]);
A = [0 1 0; 0 0 1; -6 -11 -6]; B = [0; 0; 1]; C = [1 0 0];

% models, arithmetic and conversions
H = 1 / (s + 1);
assert(isa(H, 'tf') && isequal(H.Numerator{1}, [0 1]) && isequal(H.den{1}, [1 1]) && H.Ts == 0);
F = H + H; assert(isequal(F.num{1}, [0 2 2]) && isequal(F.den{1}, [1 2 1]));
F = (s + 1) * 5 / (s ^ 2 + 2 * s + 5) / s; assert(isequal(F.den{1}, [1 2 5 0]) && isequal(F.num{1}, [0 0 5 5]));
F = 2 - H; assert(isequal(F.num{1}, [2 1]));
T = feedback(G, 1); assert(isequal(T.den{1}, [1 3 5]) && isequal(T.num{1}, [0 1 2]));
T = feedback(G, tf(1, [1 0]), 1); near(T.den{1}, [1 2 2 -2]);
assert(isequal(series(H, G).den{1}, conv([1 1], [1 2 3])) && isequal(parallel(H, 1).num{1}, [1 2]));
S = ss(A, B, C, 0);
assert(isa(S * H, 'ss') && isa(zpk(H) * G, 'zpk') && isequal(size(S), [1 1]) && order(S) == 3);
[n, d] = tfdata(S, 'v'); near(n, [0 0 0 1]); near(d, [1 6 11 6]);
[z, p, k] = zpkdata(zpk([], [-1 -2], 3), 'v'); assert(isempty(z) && isequal(p, [-1; -2]) && k == 3);
near(sort(pole(S)), [-3; -2; -1]); near(zero(G), -2); near(tzero([1 2 0; 0 -1 1; 0 0 -3], [1 0; 0 1; 1 1], [1 0 0; 0 1 0], zeros(2)), -4);
[a, b, c, d] = tf2ss([1 2], [1 2 3]); assert(isequal(a, [-2 -3; 1 0]) && isequal(b, [1; 0]) && isequal(c, [1 2]) && d == 0);
[n, d] = ss2tf(a, b, c, 1); near(n, [1 3 5]); near(d, [1 2 3]);
[z, p, k] = tf2zp([2 4], [1 3 2]); near(z, -2); near(sort(p), [-2; -1]); assert(k == 2);
[n, d] = zp2tf([], [-1; -2], 5); assert(isequal(n, [0 0 5]) && isequal(d, [1 3 2]));
[a, b, c, d] = zp2ss(-3, [-1; -2], 2); near(evalfr(ss(a, b, c, d), 1), 2 * 4 / 6);
[z, p, k] = ss2zp(A, B, C, 0); assert(isempty(z)); near(k, 1);
M = [H; G] * [1 2]; assert(isequal(size(M), [2 2])); near(dcgain(M), [1 2; 2/3 4/3]); near(dcgain(ss(M)), [1 2; 2/3 4/3]);
near(dcgain(tf(ss(M))), [1 2; 2/3 4/3]); assert(isequal(size(M(2, 1)), [1 1]));
near(dcgain(append(H, G)), [1 0; 0 2/3]); assert(isinf(dcgain(1 / s)));
R = minreal((s + 1) * (s + 2) / ((s + 1) * (s + 3))); near(R.den{1}, [1 3]); near(pole(minreal(ss(A, [1; -1; 1], C, 0))), -1);
near(evalfr(inv(ss(G + 1)), 1), 2 / 3); near(evalfr(H ^ -2, 1), 4);
G.Numerator = {[0 3 6]}; near(dcgain(G), 2); G.num{1}(3) = 2; near(dcgain(G), 2 / 3); G = tf([1 2], [1 2 3]);
assert(fails(@() tf(1, 0)) && fails(@() ss(A, B, 1, 0)) && fails(@() H + tf(1, [1 1], 0.1)) && fails(@() feedback(H, -s - 1)));
assert(isstable(P) && ~isstable(1 / s) && isproper(H) && issiso(H) && ~isproper(s));

% display
t = evalc('G'); assert(strcmp(t, sprintf('\nG =\n\n      s + 2\n  -------------\n  s^2 + 2 s + 3\n \nContinuous-time transfer function.\n\n')));
t = evalc('disp(zpk([-1 0], [2 -1+2i -1-2i], 5))'); assert(contains(t, '5 s (s+1)') && contains(t, '(s-2) (s^2 + 2s + 5)'));
t = evalc('disp(tf([1 -0.5], [1 0 0.25], 0.1))'); assert(contains(t, 'z - 0.5') && contains(t, 'z^2 + 0.25') && contains(t, 'Sample time: 0.1 seconds'));
assert(contains(evalc('disp(pid(2, 3))'), 'Kp = 2, Ki = 3') && contains(evalc('S'), 'state-space'));

% sampling
D = c2d(G, 0.1); near(D.num{1}, [0 0.09952473398055 -0.08144305116733]); near(D.den{1}, [1 -1.79160822885815 0.81873075307798]);
D = c2d(G, 0.1, 'tustin'); near(D.num{1}, [0.04966139954853 0.00902934537246 -0.04063205417607]);
D = c2d(G, 0.1, 'foh'); near(D.num{1}, [0.04987995603339 0.00903179733909 -0.04083007055925]);
D = c2d(G, 0.1, 'matched'); near(dcgain(D), 2 / 3); near(sort(pole(D)), sort(exp(0.1 * pole(G))));
D = d2c(c2d(G, 0.1)); near(D.den{1}, [1 2 3]); near(D.num{1}, [0 1 2]); D = d2c(c2d(G, 0.1, 'tustin'), 'tustin'); near(D.num{1}, [0 1 2]);
D = c2d(S, 0.1); near(D.B, [0.00014363074072; 0.00409706628086; 0.07381546611541]);

% time responses
near(step(G, 0:0.5:4)([2 3 5 9]), [0.45213141277505 0.71407021463076 0.76232912774319 0.65424343519553]);
near(impulse(G, 0:0.5:4)([2 3 5 9]), [0.7397292093469 0.31431608174577 -0.09927161198778 0.00724739651127]);
t = (0:0.1:5)'; y = lsim(G, sin(t), t); near(y([11 31 51]), [0.3815779348345 0.36309656683073 -0.78995053331523]);
y = step(tf(1, [1 1], 'InputDelay', 0.5), t); near(y([5 6 16]), [0 0 1 - exp(-1)]);
[y, t] = step(tf(1, [1 -0.5], 1), 3); near(y, [0 1 1.5 1.75]); near(t, 0:3);
y = initial(ss(-1, 1, 1, 0), 2, [0 1 2]); near(y, 2 * exp(-(0:2)));
q = stepinfo(tf(25, [1 4 25])); assert(abs(q.RiseTime - 0.2927) < 1e-3 && abs(q.SettlingTime - 1.6819) < 1e-3 && abs(q.Overshoot - 100 * exp(-2 * pi / sqrt(21))) < 0.01 && abs(q.PeakTime - pi / sqrt(21)) < 0.01);

% frequency responses
[m, p, w] = bode(P, [0.1 1 10]); near(m(:), [3.94074134736629 sqrt(2) 0.00394074134737]); near(p(:), [-17.13177941249893 -135 -252.86822058750104]);
[m, p] = bode(tf(1, [1 0 0]), 2); near([m p], [0.25 -180]); [m, p] = bode(tf([1 -1], [1 1]), 1e-6); assert(abs(p - 180) < 1e-3);
[gm, pm, wg, wp] = margin(P); near([gm pm wg wp], [2 27.141630595376228 sqrt(3) 1.2328187619393802]);
[gm, pm, wg, wp] = margin(tf(10, [1 3 2 0])); near([gm pm wg wp], [0.6 -12.997208015488695 sqrt(2) 1.8022033046069248]);
[gm, pm, wg, wp] = margin(c2d(tf(1, [1 1 0]), 0.5)); near([gm pm wg wp], [4.361993867092268 40.75797738265402 1.9263350885443924 0.7824995223923255]);
[re, im] = nyquist(H, 1); near([re im], [0.5 -0.5]); near(squeeze(freqresp(H, [0 1])), [1; 0.5 - 0.5i]);
near([norm(G) norm(G, inf)], [0.7637626158257198 0.8194724921610407]); near(bandwidth(H), sqrt(10 ^ 0.3 - 1));
[wn, z] = damp(G); near([wn(1) z(1)], [sqrt(3) 1 / sqrt(3)]);
[r, k] = rlocus(tf(1, [1 2 0]), [0 1 2]); near(sort(r(:, 1)), [-2; 0]); near(r(:, 2), [-1; -1]); near(sort(imag(r(:, 3))), [-1; 1]);

% matrix equations and design
Q = diag([1 2 3]);
[k, X, e] = lqr(A, B, Q, 0.5); near(k, [0.16441400296898 0.57527234052558 0.56890741912619]); near(X(1, :), [2.67738545205769 2.24673243933416 0.08220700148449]);
[k, X] = dlqr(D.A, D.B, Q, 0.5); near(k, [-0.00232136655027 0.26430078005825 0.40856906104622]); near(X(1, :), [27.28009839311927 22.471232604681 0.97415785864709]);
near(lyap(A, Q)(:, 1), [1.85833333333333 -0.5 -1.10833333333333]); X = dlyap(D.A, Q); near(X(1, 1:2), [19.08331647761413 -5.01672720385848]);
near(gram(S, 'c')(1, 1), 1 / 120); near(ctrb(A, B), [0 0 1; 0 1 -6; 1 -6 25]); assert(rank(obsv(A, C)) == 3);
near(acker(A, B, [-5 -6 -7]), [204 96 12]); near(place(A, B, [-5 -6 -7]), [204 96 12]);
A2 = [0 1 0; 0 0 1; 1 2 3]; B2 = [1 0; 0 0; 0 1]; k = place(A2, B2, [-1+1i -1-1i -4]); near(poly(eig(A2 - B2 * k)), poly([-1+1i -1-1i -4]));
[~, l] = kalman(ss(A, [B eye(3)], C, 0), eye(3), 2); near(l, [0.52119563819721; -0.1141775533621; -0.32428140523305]);
near(icare(0, 1, 1), 1); near(idare(1, 1, 1), (1 + sqrt(5)) / 2);
[n, d] = pade(0.5, 3); near(n, [-1 24 -240 960]); near(d, [1 24 240 960]);
b = balreal(S); near(diag(gram(b, 'c')), diag(gram(b, 'o'))); near(hsvd(S), diag(gram(b, 'c')));
c = pid(2, 3, 0.5, 0.01); near(evalfr(tf(c), 2), 2 + 3 / 2 + 0.5 * 2 / 1.02); near(pid(tf(c)).Kd, 0.5);
for kind = {'P', 'PI', 'PD', 'PID', 'PIDF'}
    [c, info] = pidtune(P, kind{1}); L = feedback(P * tf(c), 1);
    assert(info.Stable && isstable(L) && info.PhaseMargin > 45);
    if any(kind{1} == 'I'), near(dcgain(L), 1); end
end
[r, p, k] = residue([1 2 3 4], [1 4 5 2]); near(r, [-2 0 2]); near(p, [-2 -1 -1]); assert(k == 1);
[b, a] = residue(r, p, k); near(b, 1:4); near(a, [1 4 5 2]);

% plots must not fail
step(G, 'r', P); impulse(D); bode(G, P, 'g--'); bodemag(M); nyquist(P); nichols(P); rlocus(P); pzmap(P); margin(P); sigma(M); lsim(G, ones(5, 1), 0:4); step(M); close all

function near(a, b)
    a = a(:); b = b(:);
    if numel(a) ~= numel(b) || ~all(abs(a - b) <= 1e-7 * max(1, abs(b))), disp(a.'), disp(b.'), error('Values differ.'); end
end
function t = fails(f)
    t = false;
    try, f(); catch, t = true; end
end
