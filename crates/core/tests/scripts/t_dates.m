% datetime, duration and calendarDuration.
t = datetime(2024, 1, 31);
assert(isdatetime(t) && t.Year == 2024 && month(t) == 1 && strcmp(char(t), '31-Jan-2024') && isequal(size([t t + 1]), [1 2]));
assert(isequal(t + calmonths(1:3), datetime(2024, 2:4, [29 31 30])) && isequal(t - caldays(31), datetime(2023, 12, 31)));
assert(isequal(datetime('2024-03-01 12:30:00') - t, duration(732, 30, 0)) && strcmp(char(hours(3)), '3 hr') && strcmp(char(duration(1, 2, 3)), '01:02:03'));
assert(isequal(datetime(2024, 2, 30), datetime(2024, 3, 1)) && isequal(datetime([2020 5 6; 2021 7 8]), [datetime(2020, 5, 6); datetime(2021, 7, 8)]));
assert(isequal(datetime('05.06.2020', 'InputFormat', 'dd.MM.yyyy'), datetime(2020, 6, 5)) && isequal(datetime('15-Mar-2021 08:09:10'), datetime(2021, 3, 15, 8, 9, 10)));
assert(isequal(datetime({'2020-01-01', '', '2020-01-03'}) + 0 == datetime(2020, 1, 1:3), [true false true]));
assert(isequal(isnat([t NaT]), [false true]) && isnat(datetime('NaT')) && isequal(ismissing([t NaT]), [false true]));
x = t:caldays(1):datetime(2024, 2, 3); assert(numel(x) == 4 && x(end) == datetime(2024, 2, 3) && isequal(x, t:datetime(2024, 2, 3)));
x = t:hours(6):t + 1; assert(numel(x) == 5 && isequal(hour(x), [0 6 12 18 0]));
x = datetime(2024, 1, 31):calmonths(1):datetime(2024, 5, 31); assert(isequal(day(x), [31 29 31 30 31]));
assert(t > '2019-05-05' && t < datetime(2025, 1, 1) && ~(t == '2024-02-01'));
assert(isequal(sort([t + 2, t, t + 1], 'descend'), [t + 2, t + 1, t]) && max([t t + 1]) == t + 1 && isequal(unique([t t + 1 t]), [t t + 1]));
assert(mean([t t + 2]) == t + 1 && isequal(diff([t t + 1 t + 3]), hours([24 48])));
c = between(datetime(2020, 1, 15), datetime(2021, 3, 20)); assert(calmonths(c) == 14 && caldays(c) == 5 && strcmp(char(c), '1y 2mo 5d'));
assert(strcmp(char(calyears(1) + caldays(2) + hours(3)), '1y 2d 3h 0m 0s'));
assert(dateshift(t, 'end', 'year') == datetime(2024, 12, 31) && dateshift(datetime(2024, 5, 17), 'start', 'month') == datetime(2024, 5, 1) && dateshift(datetime(2024, 5, 17), 'start', 'week') == datetime(2024, 5, 12));
assert(weekday(datetime(2024, 1, 31)) == 4 && strcmp(day(t, 'name'), 'Wednesday') && isequal(month(t, 'name'), {'January'}) && day(datetime(2024, 3, 1), 'dayofyear') == 61 && week(datetime(2024, 12, 30), 'iso-weekofyear') == 1);
t.Format = 'yyyy/MM/dd HH:mm'; assert(strcmp(char(t), '2024/01/31 00:00') && string(t, 'dd MMMM yyyy') == "31 January 2024"); t.Hour = 5; assert(strcmp(char(t), '2024/01/31 05:00'));
assert(isequal(datetime(datenum(2020, 5, 6), 'ConvertFrom', 'datenum'), datetime(2020, 5, 6)) && posixtime(datetime(1970, 1, 2)) == 86400 && datetime(0, 'ConvertFrom', 'posixtime') == datetime(1970, 1, 1) && datenum(datetime(2020, 5, 6)) == datenum(2020, 5, 6));
z = datetime(2024, 7, 1, 12, 0, 0, 'TimeZone', '+02:00'); assert(tzoffset(z) == hours(2)); z.TimeZone = 'UTC'; assert(z.Hour == 10); z.TimeZone = '-05:30'; assert(z.Hour == 4 && z.Minute == 30);
if exist('/usr/share/zoneinfo/America/New_York', 'file')
    z = datetime(2024, 7, 1, 12, 0, 0, 'TimeZone', 'Europe/Berlin'); assert(tzoffset(z) == hours(2)); z.TimeZone = 'America/New_York'; assert(z.Hour == 6);
    z = datetime(2050, [1 7], 1, 'TimeZone', 'America/New_York'); assert(isequal(hours(tzoffset(z)), [-5 -4]));
    z = datetime([1995 2015 2030], 7, 1, 'TimeZone', 'Europe/Istanbul'); assert(isequal(hours(tzoffset(z)), [3 3 3]));
end
d = hours(1) + minutes(30); assert(d == minutes(90) && hours(d) == 1.5 && d / minutes(30) == 3 && 2 * d == hours(3) && sum([d d]) == hours(3) && isduration(d));
assert(isequal(duration({'01:30:00', '00:00:10'}), [hours(1.5) seconds(10)]) && seconds(duration(0, 1, 5)) == 65 && minutes(5) > seconds(10) && mod(hours(25), hours(24)) == hours(1));
d.Format = 'mm:ss'; assert(strcmp(char(d), '90:00')); d = seconds(3.25); d.Format = 'hh:mm:ss.SS'; assert(strcmp(char(d), '00:00:03.25')); assert(strcmp(char(-hours([1])), '-1 hr'));
a = NaT(1, 3); a(2) = datetime(2020, 1, 1); assert(isequal(isnat(a), [true false true])); a(5) = datetime(2021, 1, 1); assert(numel(a) == 5);
n = 0; for q = datetime(2020, 1, 1):datetime(2020, 1, 3), n = n + day(q); end, assert(n == 6);
s = struct('when', datetime(2020, 1, 2), 'len', hours(2)); w = evalc('s'); assert(contains(w, 'when: 02-Jan-2020') && contains(w, 'len: 2 hr'));
assert(strcmp(sprintf('%s', datetime(2020, 1, 2)), '02-Jan-2020') && "on " + datetime(2020, 1, 2) == "on 02-Jan-2020");
w = evalc('x = [datetime(2020,1,2) NaT]'); assert(contains(w, '1×2 datetime array') && contains(w, '   02-Jan-2020   NaT'));
assert(isequal(isbetween(datetime(2020, 1, 1:3), datetime(2020, 1, 2), datetime(2020, 1, 9)), [false true true]) && isequal(ismember(datetime(2020, 1, 1:2), datetime(2020, 1, 2)), [false true]));
try, datetime('no date'); assert(false); catch e, assert(contains(e.message, 'no date')); end
try, datetime(2020, 1, 1) + datetime(2020, 1, 1); assert(false); catch e, assert(contains(e.message, 'Addition')); end
v = arrayfun(@(k) year(datetime(2020 + k, 1, 1)), 1:3); assert(isequal(v, 2021:2023)); y = num2cell(datetime(2020, 1, 1:2)); assert(isdatetime(y{2}));
figure; plot(datetime(2020, 1, 1:10), 1:10); hold on; plot(datetime(2020, 1, 1:10), (1:10) .^ 2); close all
assert(isequal(timeofday(datetime(2020, 1, 1, 5, 0, 0)), hours(5)) && isequal(caldiff(datetime(2020, [1 3], 1)), calmonths(2)) && isequal(linspace(hours(0), hours(2), 3) * 1, hours(0:2)));
x = [1 missing 3]; assert(isnan(x(2))); x(1) = "7"; assert(x(1) == 7);
