% Tables, dates and categories.
day = datetime(2026, 3, 2) + days(0:9)';
city = categorical(["Ankara"; "Izmir"; "Ankara"; "Van"; "Izmir"; "Van"; "Ankara"; "Izmir"; "Van"; "Ankara"]);
temperature = [6 14 7 -2 15 0 9 16 1 8]';
T = table(day, city, temperature)

cold = T(T.temperature < 5, :)

G = groupsummary(T, 'city', 'mean', 'temperature')

T.fahrenheit = T.temperature*9/5 + 32;
T = sortrows(T, 'temperature', 'descend');
disp(head(T, 3))
summary(T.city)

figure
plot(day, temperature, 'o-')
ylabel('°C')
title('Temperature by day')
