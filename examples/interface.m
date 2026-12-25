% A small program with its own window: change the frequency and the shape,
% and see the curve, its table of values and its size at once.
function interface
    f = uifigure('Name', 'Wave explorer', 'Position', [100 100 720 460]);
    m = uimenu(f, 'Text', 'Wave'); uimenu(m, 'Text', 'Reset', 'MenuSelectedFcn', @reset);
    g = uigridlayout(f, [1 2]); g.ColumnWidth = {210, '1x'};
    p = uipanel(g, 'Title', 'Settings'); q = uigridlayout(p, [8 2]);
    q.RowHeight = {22, 22, 36, 22, 22, 90, '1x', 26}; q.ColumnWidth = {80, '1x'}; q.RowSpacing = 8;

    uilabel(q, 'Text', 'Shape');     shape = uidropdown(q, 'Items', {'Sine', 'Square', 'Sawtooth'}, 'ValueChangedFcn', @draw);
    uilabel(q, 'Text', 'Amplitude'); amp = uispinner(q, 'Value', 1, 'Step', 0.5, 'Limits', [0 5], 'ValueChangedFcn', @draw);
    uilabel(q, 'Text', 'Frequency'); freq = uislider(q, 'Limits', [1 10], 'Value', 2, 'ValueChangedFcn', @draw, 'ValueChangingFcn', @(s, e) draw(s, e, e.Value));
    uilabel(q, 'Text', 'Title');     name = uieditfield(q, 'Value', 'Wave', 'ValueChangedFcn', @draw);
    uilabel(q, 'Text', 'Grid');      grd = uicheckbox(q, 'Text', 'Show', 'Value', true, 'ValueChangedFcn', @draw);
    dial = uigauge(q, 'Limits', [0 5]); dial.Layout.Row = 6; dial.Layout.Column = [1 2];
    t = uitable(q, 'ColumnName', {'t', 'y'}); t.Layout.Row = 7; t.Layout.Column = [1 2];
    b = uibutton(q, 'Text', 'Reset', 'ButtonPushedFcn', @reset); b.Layout.Row = 8; b.Layout.Column = [1 2];
    ax = uiaxes(g);
    draw();

    function draw(~, ~, hz)
        if nargin < 3, hz = freq.Value; end
        x = linspace(0, 1, 400); w = 2 * pi * hz * x;
        switch shape.Value
            case 'Sine', y = sin(w);
            case 'Square', y = sign(sin(w));
            otherwise, y = 2 * mod(hz * x, 1) - 1;
        end
        y = amp.Value * y;
        plot(ax, x, y, 'LineWidth', 1.5); ylim(ax, [-5 5]); title(ax, name.Value); xlabel(ax, 't'); ylabel(ax, 'y');
        ax.XGrid = grd.Value;
        dial.Value = max(abs(y)); t.Data = round([x(1:40:end)' y(1:40:end)'], 3);
    end
    function reset(~, ~)
        shape.Value = 'Sine'; amp.Value = 1; freq.Value = 2; name.Value = 'Wave'; grd.Value = true; draw();
    end
end
