% Graphics objects, controls, callbacks, apps, dialogs and timers.
f = figure('Name', 'Test', 'Position', [100 100 400 300], 'Tag', 'main');
assert(f.Number == 1 && f == 1 && isequal(f.Position, [100 100 400 300]))
assert(isgraphics(f) && isvalid(f) && strcmp(f.Name, 'Test') && strcmp(get(f, 'Type'), 'figure'))
f.Name = 'Renamed'; assert(strcmp(get(gcf, 'Name'), 'Renamed'))

% plotted objects
h = plot(1:3, [2 4 6]);
h.LineWidth = 3; h.Color = 'r'; h.YData = [1 2 3];
assert(abs(h.LineWidth - 3) < 1e-9 && isequal(h.Color, [1 0 0]) && isequal(h.YData, [1 2 3]))
h.YData(2) = 10; assert(isequal(h.YData, [1 10 3]))
hh = plot(1:3, magic(3)); assert(numel(hh) == 3)
hh(2).LineWidth = 5; assert(abs(hh(2).LineWidth - 5) < 1e-9)
set(hh, 'Marker', 'o'); assert(strcmp(hh(3).Marker, 'o'))
ax = gca; ax.XLim = [0 5]; ax.Title.String = 'T'; ax.XLabel.String = 'x'; ax.XGrid = 'on';
assert(isequal(ax.XLim, [0 5]) && strcmp(ax.Title.String, 'T') && strcmp(ax.XGrid, 'on') && numel(ax.Children) == 3)
assert(numel(findobj(f, 'Type', 'line')) == 3 && ancestor(hh(1), 'figure') == f)
delete(hh(1)); assert(~isvalid(hh(1)) && isvalid(hh(2)))
title(ax, 'Again'); assert(strcmp(ax.Title.String, 'Again'))
plot(ax, 1:2, 1:2, 'Color', [0 1 0]); plot(3:4, 1:2, 'Parent', ax);
assert(isequal(ax.Children.XData, [3 4]))
clf

% uicontrol
global hits; hits = {};
b = uicontrol('Style', 'pushbutton', 'String', 'Go', 'Position', [10 10 80 25], 'Callback', @(s, e) log_('push', s.String));
ui_do_(b, 'click'); assert(isequal(hits, {'push', 'Go'}))
e = uicontrol(f, 'Style', 'edit', 'String', '5', 'Tag', 'field', 'Callback', @(s, e) log_(get(s, 'String')));
ui_do_(e, 'text', '7.5'); assert(str2double(get(e, 'String')) == 7.5 && strcmp(hits{end}, '7.5'))
s = uicontrol('Style', 'slider', 'Min', 0, 'Max', 10, 'Value', 3); ui_do_(s, 'number', 42); assert(s.Value == 10)
c = uicontrol('Style', 'checkbox', 'String', 'On'); assert(c.Value == 0); ui_do_(c, 'click'); assert(c.Value == 1)
p = uicontrol('Style', 'popupmenu', 'String', {'a', 'b', 'c'}); ui_do_(p, 'pick', 2);
assert(p.Value == 2 && strcmp(p.String{p.Value}, 'b'))
p.String = 'x|y'; assert(isequal(p.String, {'x'; 'y'}))
l = uicontrol('Style', 'listbox', 'String', {'a', 'b', 'c'}, 'Max', 2, 'Value', [1 3]); assert(isequal(l.Value, [1 3]))
t = uicontrol('Style', 'text', 'String', 'Label', 'Units', 'normalized', 'Position', [0.1 0.5 0.2 0.1], 'FontWeight', 'bold');
t.Units = 'pixels'; assert(max(abs(t.Position - [40 150 80 30])) < 1e-9)
q = guihandles(f); assert(q.field == e && q.main == f)
guidata(f, struct('n', 3)); d = guidata(b); assert(d.n == 3)
setappdata(f, 'k', 12); assert(getappdata(f, 'k') == 12 && isappdata(f, 'k')); rmappdata(f, 'k'); assert(~isappdata(f, 'k'))
b.Callback = {@(s, e, k) log_(k), 99}; ui_do_(b, 'click'); assert(hits{end} == 99)
b.Callback = 'fromtext = 5;'; ui_do_(b, 'click'); assert(fromtext == 5)
b.Enable = 'off'; b.Callback = @(s, e) error('no'); ui_do_(b, 'click');
b.Enable = 'on'; b.Callback = @(s, e) error('Wrong thing'); r = evalc('ui_do_(b, ''click'')');
b.Callback = @(s, e) log_(gcbo == s, gcbf == f); ui_do_(b, 'click'); assert(hits{end} && hits{end - 1})

% button groups, panels and tabs
g = uibuttongroup(f, 'Title', 'Pick', 'Position', [0 0 0.5 0.5], 'SelectionChangedFcn', @(s, e) log_(e.OldValue.String, e.NewValue.String));
r1 = uicontrol(g, 'Style', 'radiobutton', 'String', 'One'); r2 = uicontrol(g, 'Style', 'radiobutton', 'String', 'Two');
assert(r1.Value == 1 && g.SelectedObject == r1); ui_do_(r2, 'click');
assert(r1.Value == 0 && r2.Value == 1 && strcmp(hits{end}, 'Two') && strcmp(hits{end - 1}, 'One'))
r1.Value = 1; assert(r2.Value == 0)
delete(g); assert(~isvalid(r1))
tg = uitabgroup(f); t1 = uitab(tg, 'Title', 'A'); t2 = uitab(tg, 'Title', 'B'); assert(tg.SelectedTab == t1)
ui_do_(tg, 'pick', 2); assert(tg.SelectedTab == t2); tg.SelectedTab = t1; assert(strcmp(tg.SelectedTab.Title, 'A'))

% tables
u = uitable(f, 'Data', {1, 'a', true; 2, 'b', false}, 'ColumnName', {'N', 'S', 'L'}, 'ColumnEditable', [true true true], 'CellEditCallback', @(s, e) log_(e.Indices, e.PreviousData, e.NewData));
ui_do_(u, 'cell', [2 1], '12'); assert(u.Data{2, 1} == 12 && isequal(hits(end - 2:end), {[2 1], 2, 12}))
ui_do_(u, 'cell', [1 3], 'false'); assert(isequal(u.Data{1, 3}, false))
u.Data = magic(3); assert(isequal(u.Data, magic(3)))
u.Data = table([1; 2], {'x'; 'y'}, 'VariableNames', {'Num', 'Txt'}); assert(isequal(u.ColumnName(:)', {'Num', 'Txt'}))

% closing
f.CloseRequestFcn = @(s, e) log_('closing'); ui_do_(f, 'close'); assert(isvalid(f) && strcmp(hits{end}, 'closing'))
f.CloseRequestFcn = @(s, e) delete(s); close(f); assert(~isvalid(f))

% uifigure and its components
f = uifigure('Name', 'App', 'Position', [100 100 640 480]);
g = uigridlayout(f, [2 3]); g.RowHeight = {'fit', '1x'}; g.ColumnWidth = {100, '1x', '2x'};
b = uibutton(g, 'Text', 'Run', 'ButtonPushedFcn', @(s, e) log_(s.Text)); b.Layout.Row = 1; b.Layout.Column = [2 3];
assert(isequal(b.Layout.Column, [2 3])); assert(b.Position(1) == 120 && b.Position(3) == 510)
ui_do_(b, 'click'); assert(strcmp(hits{end}, 'Run'))
n = uieditfield(g, 'numeric', 'Limits', [0 10], 'Value', 5, 'ValueChangedFcn', @(s, e) log_(e.PreviousValue, e.Value));
ui_do_(n, 'number', 8); assert(n.Value == 8 && hits{end} == 8 && hits{end - 1} == 5)
try, n.Value = 11; error('x'); catch q, assert(contains(q.message, 'limits')); end
dd = uidropdown(g, 'Items', {'Red', 'Green'}, 'ItemsData', [10 20], 'Value', 20); assert(dd.Value == 20)
ui_do_(dd, 'pick', 1); assert(dd.Value == 10)
dd = uidropdown(g, 'Items', {'Red', 'Green'}); assert(strcmp(dd.Value, 'Red')); dd.Value = 'Green'; assert(strcmp(dd.Value, 'Green'))
k = uicheckbox(g, 'Text', 'Yes', 'Value', true); assert(k.Value); ui_do_(k, 'click'); assert(~k.Value)
sl = uislider(g, 'Limits', [0 50], 'Value', 25, 'ValueChangingFcn', @(s, e) log_(e.Value)); ui_do_(sl, 'sliding', 30); assert(hits{end} == 30 && sl.Value == 25)
ta = uitextarea(g, 'Value', {'one', 'two'}); assert(isequal(ta.Value, {'one'; 'two'}))
sw = uiswitch(g); ui_do_(sw, 'pick', 2); assert(strcmp(sw.Value, 'On'))
sp = uispinner(g, 'Value', 3, 'Step', 2); lb = uilistbox(g, 'Items', {'p', 'q'}, 'Multiselect', 'on', 'Value', {'p', 'q'}); assert(numel(lb.Value) == 2)
la = uilamp(g, 'Color', 'red'); assert(isequal(la.Color, [1 0 0])); uigauge(g, 'Value', 40); uiknob(g); uilabel(g, 'Text', 'Hi', 'FontColor', 'blue');
ax = uiaxes(g); plot(ax, 1:3, 1:3); ax.YLabel.String = 'y'; title(ax, 'In app'); assert(numel(ax.Children) == 1 && ax.Parent == g)
m = uimenu(f, 'Text', 'File'); mi = uimenu(m, 'Text', 'Open', 'MenuSelectedFcn', @(s, e) log_('open')); ui_do_(mi, 'click'); assert(strcmp(hits{end}, 'open'))
dp = uidatepicker(f, 'Value', datetime(2026, 3, 4)); assert(dp.Value == datetime(2026, 3, 4))
assert(numel(findobj(f, 'Type', 'uibutton')) == 1)
try, uibutton(f, 'Texxt', 'a'); error('x'); catch q, assert(contains(q.message, 'Texxt')); end
delete(f); assert(~isvalid(b))

% an app written as a class
a = CounterApp(5); ui_do_(a.Button, 'click'); ui_do_(a.Button, 'click');
assert(a.Count == 7 && strcmp(a.Label.Text, 'Count: 7'))
fig = a.UIFigure; delete(a); assert(~isvalid(fig))

% an app in a file of App Designer, and controls in pictures
fx = fullfile(getenv('CARGO_MANIFEST_DIR'), 'tests', 'fixtures'); addpath(fx); a = PackedApp(2); ui_do_(a.Button, 'click'); assert(a.Count == 3); delete(a); rmpath(fx)
f = uifigure('Position', [1 1 300 200]); uibutton(f, 'Text', 'Press <me>', 'Position', [10 150 80 22]); uitable(f, 'Data', {1.5, 'cell'}, 'ColumnName', {'A', 'B'}, 'Position', [10 10 280 100]); uilabel(f, 'Text', 'hidden', 'Visible', 'off');
n = [tempname '.svg']; exportapp(f, n); q = fileread(n); delete(n); delete(f); assert(contains(q, 'width="300"') && contains(q, 'Press &lt;me&gt;') && contains(q, 'cell') && ~contains(q, 'hidden'))

% timers
hits = {}; t = timer('ExecutionMode', 'fixedRate', 'Period', 0.01, 'TasksToExecute', 3, 'TimerFcn', @(s, e) log_('tick'));
start(t); wait(t); assert(numel(hits) == 3 && t.TasksExecuted == 3 && strcmp(t.Running, 'off')); delete(t);

% dialogs without windows
s = evalc('msgbox(''Saved'', ''Done'')'); assert(contains(s, '[Done] Saved'))
s = evalc('w = waitbar(0, ''Working'')'); waitbar(0.5, w, 'Half'); delete(w)
try, uiwait(figure); error('x'); catch q, assert(strcmp(q.identifier, 'RustLab:noWindow')); end
close all
[n, x] = hist([1 2 2 3 3 3], 3); assert(isequal(n, [1 2 3]))

function log_(varargin)
    global hits; hits = [hits varargin];
end
