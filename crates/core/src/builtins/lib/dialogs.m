% Dialog windows. Without windows they ask and answer in the terminal.
function f = dialog(varargin)
    f = figure('Units', 'pixels', 'Position', [400 400 360 160], 'MenuBar', 'none', 'NumberTitle', 'off', 'Color', [0.94 0.94 0.94], varargin{:});
end
function h = msgbox(varargin)
    [h, o] = message_(varargin, ''); if nargout == 0, clear h, end
end
function h = helpdlg(varargin)
    if nargin == 0, varargin = {'This is the default help.'}; end
    [h, o] = message_(varargin, 'Help Dialog'); if nargout == 0, clear h, end
end
function h = errordlg(varargin)
    if nargin == 0, varargin = {'This is the default error.'}; end
    [h, o] = message_(varargin, 'Error Dialog'); if nargout == 0, clear h, end
end
function h = warndlg(varargin)
    if nargin == 0, varargin = {'This is the default warning.'}; end
    [h, o] = message_(varargin, 'Warning Dialog'); if nargout == 0, clear h, end
end
function [h, o] = message_(a, title)
    o = []; h = []; text = lines_(a{1});
    if numel(a) > 1 && ~any(strcmp(a{2}, {'modal', 'non-modal', 'replace'})), title = char(a{2}); end
    if ~has_ui_(), if ~isempty(title), fprintf('[%s] ', title); end, fprintf('%s\n', text{:}); return, end
    [w, ht] = extent_(text);
    h = dialog('Name', title, 'Position', [400 400 max(w + 40, 240) ht + 80]);
    uicontrol(h, 'Style', 'text', 'String', text, 'HorizontalAlignment', 'left', 'BackgroundColor', [0.94 0.94 0.94], 'Position', [20 60 max(w, 200) ht]);
    b = uicontrol(h, 'String', 'OK', 'Position', [max(w + 40, 240) / 2 - 40, 16, 80, 26], 'Callback', @(s, e) delete(h));
    drawnow;
end
function t = lines_(t)
    if iscell(t), t = cellfun(@char, t(:), 'UniformOutput', false); elseif isstring(t), t = cellstr(t(:)); else, t = cellstr(t); end
    t = regexp(strjoin(t', newline), '\n', 'split')';
    o = {};
    for k = 1:numel(t)
        s = t{k};
        while numel(s) > 70
            j = find(s(1:70) == ' ', 1, 'last'); if isempty(j), j = 70; end
            o{end + 1, 1} = s(1:j); s = s(j + 1:end);
        end
        o{end + 1, 1} = s;
    end
    t = o;
end
function [w, h] = extent_(t)
    w = max(cellfun(@numel, t)) * 7 + 10; h = numel(t) * 16 + 6;
end
function a = questdlg(q, title, varargin)
    if nargin < 2, title = ''; end
    v = varargin; if ~isempty(v) && isstruct(v{end}), d = v{end}.Default; v(end) = []; else, d = ''; end
    if isempty(v), v = {'Yes', 'No', 'Cancel'}; if isempty(d), d = 'Yes'; end, end
    if isempty(d), if numel(v) == 1, v = {'Yes', 'No', 'Cancel', v{1}}; end, d = v{end}; v(end) = []; end
    text = lines_(q);
    if ~has_ui_()
        fprintf('%s\n', text{:}); s = input(sprintf('%s[%s]: ', sprintf('%s / ', v{1:end - 1}), v{end}), 's');
        if isempty(s), a = d; return, end
        k = find(strncmpi(s, v, numel(s)), 1); if isempty(k), a = ''; else, a = v{k}; end, return
    end
    [w, ht] = extent_(text); bw = max(80, 8 * max(cellfun(@numel, v)) + 20); w = max([w, numel(v) * (bw + 10), 240]);
    h = dialog('Name', title, 'Position', [400 400 w + 40 ht + 80]);
    uicontrol(h, 'Style', 'text', 'String', text, 'HorizontalAlignment', 'left', 'BackgroundColor', [0.94 0.94 0.94], 'Position', [20 60 w ht]);
    r = containers.Map(); r('a') = '';
    for k = 1:numel(v)
        b = uicontrol(h, 'String', v{k}, 'Position', [w + 40 - (numel(v) - k + 1) * (bw + 10) - 10, 16, bw, 26], 'Callback', @(s, e) answer_(r, v{k}, h));
        if strcmp(v{k}, d), set(b, 'FontWeight', 'bold'); end
    end
    waitfor(h);
    a = r('a');
end
function answer_(r, v, h)
    r('a') = v; delete(h);
end
function a = inputdlg(prompt, title, dims, def, varargin)
    if nargin < 1, prompt = 'Input:'; end
    if nargin < 2, title = ''; end
    if nargin < 3 || isempty(dims), dims = 1; end
    prompt = cellstr(prompt); n = numel(prompt);
    if nargin < 4 || isempty(def), def = repmat({''}, 1, n); end
    def = cellstr(def); if isvector(dims) && numel(dims) == n && n > 1, dims = dims(:); end
    if size(dims, 1) == 1, dims = repmat(dims, n, 1); end
    if ~has_ui_()
        a = cell(n, 1);
        for k = 1:n
            p = prompt{k}; if ~isempty(def{k}), p = sprintf('%s [%s]', p, def{k}); end
            s = input([p ' '], 's'); if isempty(s), s = def{k}; end, a{k} = s;
        end
        return
    end
    w = 300; if size(dims, 2) > 1, w = max(w, 7 * max(dims(:, 2))); end
    hs = 8 + 16 * dims(:, 1); ht = sum(hs) + n * 28 + 60; y = ht - 10;
    h = dialog('Name', title, 'Position', [400 400 w + 40 ht]); e = {};
    for k = 1:n
        y = y - 20; uicontrol(h, 'Style', 'text', 'String', prompt{k}, 'HorizontalAlignment', 'left', 'BackgroundColor', [0.94 0.94 0.94], 'Position', [20 y w 18]);
        y = y - hs(k); e{k} = uicontrol(h, 'Style', 'edit', 'String', def{k}, 'HorizontalAlignment', 'left', 'BackgroundColor', [1 1 1], 'Max', dims(k, 1) , 'Position', [20 y w hs(k)]); y = y - 8;
    end
    r = containers.Map(); r('a') = {};
    uicontrol(h, 'String', 'OK', 'Position', [w - 140, 16, 75, 26], 'FontWeight', 'bold', 'Callback', @(s, ev) answer_(r, cellfun(@(x) get(x, 'String'), e(:), 'UniformOutput', false), h));
    uicontrol(h, 'String', 'Cancel', 'Position', [w - 55, 16, 75, 26], 'Callback', @(s, ev) delete(h));
    waitfor(h);
    a = r('a');
end
function [k, ok] = listdlg(varargin)
    o = struct('ListString', {{}}, 'SelectionMode', 'multiple', 'InitialValue', 1, 'Name', '', 'PromptString', '', 'OKString', 'OK', 'CancelString', 'Cancel', 'ListSize', [160 300]);
    f = fieldnames(o);
    for j = 1:2:nargin
        i = find(strcmpi(varargin{j}, f)); if isempty(i), error('MATLAB:listdlg:UnknownParameter', 'Unknown parameter name passed to LISTDLG.  Name was %s', varargin{j}); end
        o.(f{i}) = varargin{j + 1};
    end
    if isempty(o.ListString), error('MATLAB:listdlg:NeedParameter', 'ListString parameter is required.'); end
    s = cellstr(o.ListString); many = ~strcmpi(o.SelectionMode, 'single');
    if ~has_ui_()
        if ~isempty(o.PromptString), t = cellstr(o.PromptString); fprintf('%s\n', t{:}); end
        for j = 1:numel(s), fprintf('%4d  %s\n', j, s{j}); end
        a = input('Numbers of your choice: ', 's'); k = str2num(a); k = k(k >= 1 & k <= numel(s)); if ~many && ~isempty(k), k = k(1); end, ok = double(~isempty(k)); return
    end
    p = {}; if ~isempty(o.PromptString), p = lines_(o.PromptString); end
    w = max(o.ListSize(1), 180); ht = o.ListSize(2); top = 18 * numel(p);
    h = dialog('Name', o.Name, 'Position', [400 300 w + 40 ht + 80 + top]);
    if ~isempty(p), uicontrol(h, 'Style', 'text', 'String', p, 'HorizontalAlignment', 'left', 'BackgroundColor', [0.94 0.94 0.94], 'Position', [20 ht + 65 w top]); end
    l = uicontrol(h, 'Style', 'listbox', 'String', s, 'Min', 0, 'Max', 1 + many, 'Value', o.InitialValue, 'Position', [20 55 w ht]);
    r = containers.Map(); r('a') = [];
    uicontrol(h, 'String', o.OKString, 'Position', [20, 16, w / 2 - 5, 26], 'FontWeight', 'bold', 'Callback', @(q, e) answer_(r, get(l, 'Value'), h));
    uicontrol(h, 'String', o.CancelString, 'Position', [25 + w / 2, 16, w / 2 - 5, 26], 'Callback', @(q, e) delete(h));
    waitfor(h);
    k = r('a'); ok = double(~isempty(k));
end
function h = waitbar(x, varargin)
    % waitbar(x, 'message', ...) opens one, waitbar(x, h, 'message') changes it.
    if ~isempty(varargin) && isa(varargin{1}, 'matlab.graphics.Graphics')
        h = varargin{1}; if ~isvalid(h), error('MATLAB:waitbar:InvalidSecondInput', 'The window of the progress bar was closed.'); end
        set(findobj(h, 'Tag', 'bar_'), 'Value', x);
        if numel(varargin) > 1, set(findobj(h, 'Tag', 'text_'), 'String', varargin{2}); end
    elseif isempty(varargin) && ~isempty(findobj('Tag', 'waitbar_'))
        h = findobj('Tag', 'waitbar_'); h = h(end); set(findobj(h, 'Tag', 'bar_'), 'Value', x);
    else
        s = ''; name = ''; if ~isempty(varargin), s = varargin{1}; end
        k = find(strcmpi(varargin, 'Name')); if ~isempty(k), name = varargin{k + 1}; end
        c = find(strcmpi(varargin, 'CreateCancelBtn'));
        h = dialog('Name', name, 'Tag', 'waitbar_', 'Position', [400 400 360 75 + 35 * ~isempty(c)]); y = 35 * ~isempty(c);
        uicontrol(h, 'Style', 'text', 'Tag', 'text_', 'String', s, 'BackgroundColor', [0.94 0.94 0.94], 'Position', [20 40 + y 320 24]);
        uiprogress_(h, 'Tag', 'bar_', 'Value', x, 'Position', [20 15 + y 320 20]);
        if ~isempty(c), uicontrol(h, 'String', 'Cancel', 'Position', [140 10 80 26], 'Callback', varargin{c + 1}); end
    end
    drawnow; if nargout == 0, clear h, end
end
function varargout = uialert(f, text, title, varargin)
    h = msgbox(text, title); if nargout, varargout{1} = h; end
end
function a = uiconfirm(f, text, title, varargin)
    o = {'OK', 'Cancel'}; d = 1;
    for k = 1:2:numel(varargin)
        switch lower(varargin{k}), case 'options', o = cellstr(varargin{k + 1}); case 'defaultoption', d = varargin{k + 1}; end
    end
    if ~isnumeric(d), d = find(strcmp(o, d)); end
    a = questdlg(text, title, o{:}, o{d}); if isempty(a), a = o{end}; end
end
function c = uisetcolor(varargin)
    c = [0 0 0]; for k = 1:nargin, if isnumeric(varargin{k}) && numel(varargin{k}) == 3, c = varargin{k}; end, end
    a = inputdlg({'Red (0-1)', 'Green (0-1)', 'Blue (0-1)'}, 'Select a color', 1, {num2str(c(1)), num2str(c(2)), num2str(c(3))});
    if isempty(a), if nargin == 0, c = 0; end, return, end
    v = str2double(a)'; if any(isnan(v)), return, end, c = min(max(v, 0), 1);
end
function varargout = beep(varargin), fprintf('%s', char(7)); if nargout, varargout{1} = 'on'; end, end
function varargout = movegui(h, varargin), if nargout, varargout{1} = h; end, end
function align(varargin), end
function b = isappdata(h, name), b = isfield(appdata_(h), name); end
function setappdata(h, name, v), d = appdata_(h); d.(name) = v; set(h, 'Handle', d); end
function rmappdata(h, name), set(h, 'Handle', rmfield(appdata_(h), name)); end
function v = getappdata(h, name)
    d = appdata_(h); if nargin < 2, v = d; elseif isfield(d, name), v = d.(name); else, v = []; end
end
function d = appdata_(h)
    d = get(h, 'Handle'); if isempty(d), d = struct(); end
end
