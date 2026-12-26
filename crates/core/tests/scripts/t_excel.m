% Excel workbooks. The fixture was put together by hand in the layout that Excel writes.
fx = fullfile(getenv('CARGO_MANIFEST_DIR'), 'tests', 'fixtures', 'book.xlsx'); d = tempname; mkdir(d); F = @(n) fullfile(d, n);
% --- reading
assert(isequal(sheetnames(fx), ["Data & more"; "Other"]))
T = readtable(fx); assert(isequal(T.Properties.VariableNames, {'Name', 'Value', 'WhenItWas', 'Ok'}) && isequal(T.Name, {'Ay şe'; 'Veli'}) && isequal(T.Value, [1.5; 3]))
assert(islogical(T.Ok) && isequal(T.Ok, [true; false]) && isequal(T.WhenItWas, [datetime(2023, 3, 15, 12, 0, 0); datetime(2023, 3, 16)]))
assert(isequaln(readmatrix(fx, 'Sheet', 2, 'Range', 'C3:D5'), [7 NaN; NaN -2000; NaN NaN]) && isequaln(readmatrix(fx, 'Sheet', 2, 'Range', [3 3 4 4]), [7 NaN; NaN -2000]))
c = readcell(fx); assert(isequal(size(c), [3 4]) && isequal(c{1, 1}, 'Name') && isdatetime(c{2, 3}) && isequal(c{3, 2}, 3) && isequal(c{3, 4}, false))
T = readtable(fx, 'Range', 'A1:B3', 'ReadRowNames', true, 'TextType', 'string'); assert(isequal(T.Properties.RowNames, {'Ay şe'; 'Veli'}) && T{'Veli', 'Value'} == 3)
% --- writing into an existing book keeps the rest
copyfile(fx, F('e.xlsx')); writematrix([10; 20], F('e.xlsx'), 'Range', 'B2'); T = readtable(F('e.xlsx')); assert(isequal(T.Value, [10; 20]) && isequal(T.Name, {'Ay şe'; 'Veli'}) && isdatetime(T.WhenItWas))
Q = table([1; 2], {'x'; 'y'}, [true; false], datetime(2024, 1, [2; 3]), 'VariableNames', {'n', 's', 'b', 'd'}); writetable(Q, F('e.xlsx'), 'Sheet', 'New');
assert(isequal(sheetnames(F('e.xlsx')), ["Data & more"; "Other"; "New"]) && isequal(readtable(F('e.xlsx'), 'Sheet', 'New'), Q) && isequal(readmatrix(F('e.xlsx'), 'Sheet', 'Other', 'Range', 'C3:C3'), 7))
% --- new books
writecell({1, 'a & <b>'; NaN, true}, F('n.xlsx'), 'Range', 'B3'); [n, t, r] = xlsread(F('n.xlsx')); assert(n(1) == 1 && isequal(t{1, 2}, 'a & <b>') && isequal(size(r), [2 2]))
writematrix(magic(3), F('n.xlsx'), 'WriteMode', 'append'); assert(isequal(readmatrix(F('n.xlsx'), 'Range', 'A5:C7'), magic(3)))
writematrix([1 2], F('n.xlsx'), 'WriteMode', 'overwritesheet'); assert(isequal(readmatrix(F('n.xlsx')), [1 2])); writematrix(5, F('n.xlsx'), 'Sheet', 3); assert(numel(sheetnames(F('n.xlsx'))) == 3)
xlswrite(F('n.xlsx'), {'z'}, 'S2', 'AA10'); c = readcell(F('n.xlsx'), 'Sheet', 'S2'); assert(isequal(c, {'z'})); assert(isequal(readcell(F('n.xlsx'), 'Sheet', 'S2', 'Range', 'AA10:AA10'), {'z'}))
x = [pi 1e-300 -1.7976931348623157e308 1/3]; writematrix(x, F('p.xlsx')); assert(isequal(readmatrix(F('p.xlsx')), x))
% --- errors
fails = {@() readtable(F('no.xlsx')), @() readmatrix(fx, 'Sheet', 'Q'), @() readmatrix(fx, 'Sheet', 9), @() readmatrix(fx, 'Range', '1A'), @() writecell({[1 2]}, F('n.xlsx')), @() writematrix(1, F('n.xls')), @() writematrix(1, F('n.xlsx'), 'Sheet', 'a/b')};
for k = 1:numel(fails), try, fails{k}(); bad = true; catch e, bad = ~startsWith(e.identifier, 'MATLAB:spreadsheet:'); end, assert(~bad, sprintf('%d', k)), end
h = fopen(F('bad.xlsx'), 'w'); fwrite(h, 'PK not a book'); fclose(h); try, readtable(F('bad.xlsx')); error('no error'); catch e, assert(contains(e.message, 'not an Excel workbook')), end
rmdir(d, 's')
