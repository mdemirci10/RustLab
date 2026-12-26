% Computer vision: find corners, join two pictures, and follow moving objects.
rng(1)

%% Two views of one scene
[x, y] = meshgrid(1:200, 1:140);
scene = 0.35 + 0.1*sin(x/25).*cos(y/30);
for k = 1:25
    r = randi([10 110]); c = randi([10 170]); h = randi([8 20]); w = randi([8 20]);
    scene(r:r+h, c:c+w) = rand;
end
turn = 8;
move = affine2d([cosd(turn) sind(turn) 0; -sind(turn) cosd(turn) 0; 12 -6 1]);
view2 = imwarp(scene, move, 'OutputView', imref2d(size(scene)));

%% Match corners, and find the movement from them
p1 = detectHarrisFeatures(scene);
p2 = detectHarrisFeatures(view2);
[f1, p1] = extractFeatures(scene, p1);
[f2, p2] = extractFeatures(view2, p2);
pairs = matchFeatures(f1, f2);
m1 = p1.Location(pairs(:, 1), :);
m2 = p2.Location(pairs(:, 2), :);
[found, inside] = estimateGeometricTransform2D(m1, m2, 'similarity');
fprintf('%d corners matched, %d agree\n', size(pairs, 1), nnz(inside));
fprintf('Turned by %.2f degrees (true: %.2f)\n', atan2d(found.T(1, 2), found.T(1, 1)), turn);

figure
subplot(1, 2, 1), imshow(scene), hold on, plot(m1(:, 1), m1(:, 2), 'g+'), title('First view')
subplot(1, 2, 2), imshow(view2), hold on, plot(m2(:, 1), m2(:, 2), 'g+'), title('Second view')

%% Moving objects in a film
detector = vision.ForegroundDetector('NumTrainingFrames', 10, 'InitialVariance', 0.01);
blobs = vision.BlobAnalysis('MinimumBlobArea', 60);
path = [];
for k = 1:60
    frame = 0.4 + 0.02*randn(100, 160);
    if k > 15
        c = 2*k; r = 40 + round(15*sin(k/8));
        frame(r:r+13, c:c+17) = 0.9;
    end
    mask = imopen(step(detector, frame), strel('square', 3));
    [~, centre] = step(blobs, mask);
    path = [path; centre];
end
fprintf('The object was seen in %d of 45 frames\n', size(path, 1));
figure
imshow(frame), hold on, plot(path(:, 1), path(:, 2), 'r.-'), title('Path of the moving object')
