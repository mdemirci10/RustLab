% table, timetable and categorical.
Name = ["Ada"; "Bob"; "Cem"]; Age = [36; 41; 29]; City = {'Izmir'; 'Ankara'; 'Izmir'};
T = table(Name, Age, City);
assert(istable(T) && isequal(size(T), [3 3]) && height(T) == 3 && width(T) == 3 && isequal(T.Properties.VariableNames, {'Name', 'Age', 'City'}));
assert(T.Age(2) == 41 && T{2, 'Age'} == 41 && isequal(T.City{3}, 'Izmir') && isequal(T{:, 2}, Age) && isequal(T.(2), Age) && T.Name(end) == "Cem" && isequal(T{end, 2}, 29));
R = T(T.Age > 30, {'Name', 'Age'}); assert(isequal(size(R), [2 2]) && isequal(R.Age, [36; 41]));
T.Height = [1.7; 1.82; 1.655]; T.Age(1) = 37; T{2, 'Age'} = 42; assert(isequal(T.Age, [37; 42; 29]) && width(T) == 4);
T(end + 1, :) = {"Deniz", 50, 'Bursa', 1.6}; assert(height(T) == 4 && strcmp(T.City{4}, 'Bursa') && T.Name(4) == "Deniz");
T(1, :) = []; T.Height = []; assert(isequal(size(T), [3 3]) && T.Age(1) == 42);
[S, i] = sortrows(T, 'Age', 'descend'); assert(isequal(S.Age, [50; 42; 29]) && isequal(i, [3; 1; 2]));
S = sortrows(T, {'City', 'Age'}, {'descend', 'ascend'}); assert(isequal(S.City, {'Izmir'; 'Bursa'; 'Ankara'}));
T.Properties.VariableNames{2} = 'Years'; assert(isequal(T.Years, [42; 29; 50])); T = renamevars(T, 'Years', 'Age'); T.Properties.VariableUnits = {'', 'yr', ''}; assert(strcmp(T.Properties.VariableUnits{2}, 'yr'));
w = evalc('T'); assert(contains(w, '3×3 table') && contains(w, '    _______    ___    __________') && contains(w, '{''Ankara''}'));
U = [T; {"Efe", 33, 'Izmir'}]; assert(height(U) == 4 && U.Age(4) == 33); V = [T(:, 1) T(:, 'Age')]; assert(width(V) == 2);
% row names
P = table([1; 2; 3], {'a'; 'b'; 'c'}, 'VariableNames', {'N', 'L'}, 'RowNames', {'x', 'y', 'z'});
assert(P{'y', 'N'} == 2 && isequal(P({'z', 'x'}, :).N, [3; 1]) && isequal(P.Row, {'x'; 'y'; 'z'})); P('w', :) = {9, 'q'}; assert(P{'w', 'N'} == 9 && height(P) == 4);
% grouping
G = table({'a'; 'b'; 'a'; 'b'; 'a'}, [1; 2; 3; 4; 5], [10; 20; 30; 40; NaN], 'VariableNames', {'K', 'X', 'Y'});
H = groupsummary(G, 'K', {'mean', 'max'}, {'X', 'Y'}); assert(isequal(H.GroupCount, [3; 2]) && isequal(H.mean_X, [3; 3]) && isequal(H.mean_Y, [20; 30]) && isequal(H.max_X, [5; 4]));
H = groupcounts(G, 'K'); assert(isequal(H.Percent, [60; 40]));
H = varfun(@sum, G, 'InputVariables', 'X', 'GroupingVariables', 'K'); assert(isequal(H.sum_X, [9; 6]) && isequal(varfun(@mean, G, 'InputVariables', {'X'}, 'OutputFormat', 'uniform'), 3));
H = rowfun(@(a, b) a + b, G, 'InputVariables', {'X', 'Y'}, 'OutputVariableNames', 'S'); assert(isequaln(H.S, G.X + G.Y));
[g, k] = findgroups(G.K); assert(isequal(g, [1; 2; 1; 2; 1]) && isequal(k, {'a'; 'b'}) && isequal(splitapply(@sum, G.X, g), [9; 6]));
[s, b, n] = groupsummary([1; 2; 3], [1; 1; 2], 'sum'); assert(isequal(s, [3; 3]) && isequal(b, [1; 2]) && isequal(n, [2; 1]));
% joining
A = table([1; 2; 3], {'x'; 'y'; 'z'}, 'VariableNames', {'Id', 'L'}); B = table([3; 1; 4], [30; 10; 40], 'VariableNames', {'Id', 'V'});
J = innerjoin(A, B); assert(isequal(J.Id, [1; 3]) && isequal(J.V, [10; 30]) && isequal(J.L, {'x'; 'z'}));
J = outerjoin(A, B, 'MergeKeys', true); assert(isequal(J.Id, [1; 2; 3; 4]) && isequaln(J.V, [10; NaN; 30; 40]) && isempty(J.L{4}));
J = outerjoin(A, B, 'Type', 'left'); assert(isequal(J.Properties.VariableNames, {'Id_A', 'L', 'Id_B', 'V'}) && height(J) == 3);
J = join(A(1:2:3, :), B); assert(isequal(J.V, [10; 30]));
% changing variables
Q = addvars(A, [7; 8; 9], 'Before', 'L', 'NewVariableNames', 'Mid'); assert(isequal(Q.Properties.VariableNames, {'Id', 'Mid', 'L'}));
Q = movevars(Q, 'L', 'Before', 1); assert(strcmp(Q.Properties.VariableNames{1}, 'L')); Q = removevars(Q, 'Mid'); assert(width(Q) == 2);
M = table([1 2; 3 4], 'VariableNames', {'M'}); assert(isequal(M.M, [1 2; 3 4]) && isequal(splitvars(M).M_2, [2; 4]) && isequal(M{:, :}, [1 2; 3 4]));
S = stack(table([1; 2], [3; 4], [5; 6], 'VariableNames', {'I', 'a', 'b'}), {'a', 'b'}, 'NewDataVariableName', 'v', 'IndexVariableName', 'k'); assert(isequal(S.v, [3; 5; 4; 6]) && isequal(cellstr(S.k), {'a'; 'b'; 'a'; 'b'}));
S = unstack(S, 'v', 'k'); assert(isequal(S.b, [5; 6]));
% conversion
assert(isequal(table2array(array2table([1 2; 3 4])), [1 2; 3 4]) && isequal(array2table([1 2], 'VariableNames', {'p', 'q'}).q, 2));
C = cell2table({1, 'a'; 2, 'b'}, 'VariableNames', {'n', 't'}); assert(isequal(C.n, [1; 2]) && isequal(C.t, {'a'; 'b'}) && isequal(table2cell(C), {1, 'a'; 2, 'b'}));
s = table2struct(C); assert(numel(s) == 2 && strcmp(s(2).t, 'b')); D = struct2table(s); assert(isequal(D, C) && isequal(table2struct(C, 'ToScalar', true).n, [1; 2]));
% missing values
N = table([1; NaN; 3], {'a'; ''; 'c'}, ["x"; "y"; missing]); assert(isequal(ismissing(N), logical([0 0 0; 1 1 0; 0 0 1])) && height(rmmissing(N)) == 1);
F = fillmissing(N, 'constant', {0, 'none', "?"}); assert(isequal(F.Var1, [1; 0; 3]) && strcmp(F.Var2{2}, 'none') && F.Var3(3) == "?");
E = table(); E.a = [1; 2]; E.b = {'u'; 'v'}; assert(isequal(size(E), [2 2]) && isempty(table()) && isequal(unique([E; E]), E));
Z = table('Size', [2 3], 'VariableTypes', {'double', 'string', 'datetime'}, 'VariableNames', {'a', 'b', 'c'}); assert(isequal(Z.a, [0; 0]) && isnat(Z.c(1)));
for k = 1:3, L.x(k, 1) = k; end, L = struct2table(L); assert(isequal(L.x, [1; 2; 3]));
try, T.Nothing; assert(false); catch e, assert(contains(e.message, 'Nothing')); end
try, T.x = [1; 2]; assert(false); catch e, assert(contains(e.message, 'number of rows')); end
% files
f = [tempname '.csv']; W = table([1.5; 2], {'a, b'; 'c "q"'}, datetime(2020, 1, [1; 2]), 'VariableNames', {'Num', 'Txt', 'When'});
writetable(W, f); X = readtable(f); delete(f); assert(isequal(X.Num, W.Num) && isequal(X.Txt, W.Txt) && isequal(X.When, W.When));
% categorical
c = categorical({'red', 'blue', 'red'}); assert(iscategorical(c) && isequal(categories(c), {'blue'; 'red'}) && isequal(c == 'red', [true false true]) && isequal(countcats(c), [1 2]));
c(2) = 'green'; assert(isequal(categories(c), {'blue'; 'red'; 'green'}) && strcmp(char(c(2)), 'green')); c = removecats(c); assert(numel(categories(c)) == 2); d = [c, categorical({'new'})]; assert(numel(d) == 4 && d(4) == 'new');
z = categorical([1 3 2 7], 1:3, {'low', 'mid', 'high'}, 'Ordinal', true); assert(isequal(isundefined(z), [false false false true]) && z(1) < 'mid' && max(z(1:3)) == 'high' && isequal(string(sort(z(1:3))), ["low" "mid" "high"]));
try, z(1) = 'none'; assert(false); catch e, assert(contains(e.message, 'none')); end
c = renamecats(c, 'red', 'Red'); assert(c(1) == 'Red'); c = mergecats(categorical({'a', 'b', 'c'}), {'a', 'b'}, 'ab'); assert(isequal(cellstr(c), {'ab', 'ab', 'c'}));
assert(contains(evalc('c'), '1×3 categorical array') && isequal(double(reordercats(categorical({'x', 'y'}), {'y', 'x'})), [2 1]) && isequal(cellstr(discretize([1 5 9], [0 4 10], 'categorical', {'lo', 'hi'})), {'lo', 'hi', 'hi'}));
K = table(categorical({'p'; 'q'; 'p'}), [1; 2; 3], 'VariableNames', {'C', 'X'}); H = groupsummary(K, 'C', 'sum'); assert(isequal(H.sum_X, [4; 2]) && height(K(K.C == 'p', :)) == 2);
% timetable
t = datetime(2024, 1, 1) + hours(0:12:60)'; TT = timetable(t, (1:6)', 'VariableNames', {'V'});
assert(istimetable(TT) && isequal(TT.t, t) && isequal(TT.Properties.RowTimes, t) && isequal(TT(timerange(t(2), t(4)), :).V, [2; 3]) && TT(datetime(2024, 1, 2), :).V == 3);
D = retime(TT, 'daily', 'mean'); assert(isequal(D.V, [1.5; 3.5; 5.5])); D = retime(TT, t(1:2) + hours(6), 'linear'); assert(norm(D.V - [1.5; 2.5]) < 1e-9);
D = timetable2table(TT); assert(istable(D) && width(D) == 2); D = table2timetable(D); assert(isequal(D.V, TT.V) && contains(evalc('TT'), '6×1 timetable'));
Y = synchronize(TT, timetable(t(1:2), [9; 8], 'VariableNames', {'W'})); assert(isequaln(Y.W, [9; 8; NaN; NaN; NaN; NaN])); D = timetable([1; 2], 'TimeStep', seconds(2)); assert(isequal(D.Time, seconds([0; 2])));
R = rows2vars(P(1:2, 1)); assert(R.x == 1 && R.y == 2); summary(T); head(T, 2); assert(height(head(T, 2)) == 2 && height(tail(T, 1)) == 1);
