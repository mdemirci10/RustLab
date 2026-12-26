//! Blocks of the computer vision library. Most are formulas over the image functions; those that
//! remember earlier frames are functions with persistent variables, begun afresh for each simulation.
use super::engine::from;
use super::kernel::*;
use super::library::{c, p, s, Param, Spec, ONOFF, OPEN, TS};
use super::make::Args;
use super::Block;
use crate::interp::Interp;
use crate::value::*;

pub const GROUP: &str = "Computer Vision";
const V: &str = GROUP;
const W: (f64, f64) = (70.0, 44.0);
const WIDE: (f64, f64) = (90.0, 56.0);
const NHOOD: Param = p("nhood", "ones(3)", "Neighborhood or structuring element");
const EDGE: Param = c("PadMethod", "Replicate", "Padding", &["Constant", "Replicate", "Symmetric", "Circular"]);
const HOW: Param = c("InterpMethod", "Bilinear", "Interpolation", &["Nearest neighbor", "Bilinear", "Bicubic"]);
const PORT: &[&str] = &["Specify via dialog", "Input port"];
const COLOR: Param = p("Color", "'red'", "Color: a name, a gray value or [r g b] in the range of the image");
const OPACITY: Param = p("Opacity", "0.75", "Opacity (0 to 1)");
const MAXN: Param = p("MaxCount", "10", "Rows of the output; missing ones hold -1");
const IMGTS: Param = p("SampleTime", "inf", "Sample time");

pub const SPECS: &[Spec] = &[
    s(V, "ImageFromFile", "Image From File", W, "Output an image read from a file.", &[p("FileName", "untitled.png", "File name"), IMGTS]),
    s(V, "ImageFromWorkspace", "Image From Workspace", W, "Output an image given by an expression.", &[p("Value", "checkerboard(10)", "Value"), IMGTS]),
    s(V, "VideoFromWorkspace", "Video From Workspace", W, "Output frames, one for each sample: rows by columns by frames, or by 3 by frames in color.", &[p("Signal", "rand(24,32,10)", "Signal"), p("SampleTime", "1", "Sample time"), c("FormOutputAfterFinalValue", "Hold final frame", "After the last frame", &["Hold final frame", "Repeat", "Zeros"])]),
    s(V, "FromMultimediaFile", "From Multimedia File", W, "Output the frames of an animated GIF.", &[p("FileName", "untitled.gif", "File name"), p("SampleTime", "1/15", "Sample time"), c("FormOutputAfterFinalValue", "Repeat", "After the last frame", &["Hold final frame", "Repeat", "Zeros"])]),
    s(V, "VideoViewer", "Video Viewer", W, "Show the last frame when the simulation ends.", &[OPEN]),
    s(V, "ToMultimediaFile", "To Multimedia File", W, "Write the frames to an animated GIF.", &[p("FileName", "output.gif", "File name"), p("FrameRate", "15", "Frames per second"), TS]),
    s(V, "ColorSpaceConversion", "Color Space Conversion", WIDE, "Convert the colors of an image to another space.", &[c("conversion", "R'G'B' to intensity", "Conversion", &["R'G'B' to intensity", "R'G'B' to Y'CbCr", "Y'CbCr to R'G'B'", "R'G'B' to HSV", "HSV to R'G'B'", "sR'G'B' to XYZ", "XYZ to sR'G'B'", "sR'G'B' to L*a*b*", "L*a*b* to sR'G'B'"])]),
    s(V, "ImageDataTypeConversion", "Image Data Type Conversion", WIDE, "Convert an image to another type and to the range of that type.", &[c("OutputType", "double", "Output type", &["double", "single", "uint8", "uint16", "int16"])]),
    s(V, "ImageComplement", "Image Complement", W, "Turn dark into bright.", &[]),
    s(V, "ContrastAdjustment", "Contrast Adjustment", W, "Stretch the values of an image to a range.", &[c("InputRange", "Range determined by saturating outlier pixels", "Input range", &["Full input data range [min max]", "User-defined range", "Range determined by saturating outlier pixels"]), p("InRange", "[0 1]", "User-defined input range"), p("OutRange", "[0 1]", "Output range"), p("Saturation", "[1 1]", "Pixels to saturate at both ends (%)")]),
    s(V, "HistogramEqualization", "Histogram Equalization", W, "Spread the gray levels evenly.", &[c("Adaptive", "off", "In tiles, with limited contrast", ONOFF), p("NumBins", "64", "Number of bins")]),
    s(V, "Autothreshold", "Autothreshold", W, "Turn an intensity image into a binary one by Otsu's method.", &[c("ThresholdOut", "off", "Output the threshold", ONOFF), c("Operator", ">", "White where the image is", &[">", "<="]), p("Scale", "1", "Threshold scaling factor")]),
    s(V, "GammaCorrection", "Gamma Correction", W, "Apply gamma correction, or take it away.", &[c("Operation", "Gamma", "Operation", &["Gamma", "De-gamma"]), p("Gamma", "2.2", "Gamma")]),
    s(V, "DemosaicImage", "Demosaic", W, "Turn the pattern of a color sensor into a color image.", &[c("Alignment", "RGGB", "Sensor alignment", &["RGGB", "BGGR", "GBRG", "GRBG"])]),
    s(V, "FIRFilter2D", "2-D FIR Filter", W, "Filter an image with a matrix of coefficients.", &[p("Coefficients", "fspecial('gaussian',5,1)", "Coefficients"), EDGE]),
    s(V, "MedianFilter2D", "2-D Median Filter", W, "Replace each pixel by the median around it.", &[p("NeighborhoodSize", "[3 3]", "Neighborhood size")]),
    s(V, "Convolution2D", "2-D Convolution", W, "Convolve two images.", &[c("OutputSize", "Full", "Output size", &["Full", "Same", "Valid"])]),
    s(V, "Correlation2D", "2-D Correlation", W, "Correlate two images.", &[]),
    s(V, "GaussianPyramid", "Gaussian Pyramid", W, "Halve or double the size of an image, with smoothing.", &[c("Operation", "Reduce", "Operation", &["Reduce", "Expand"]), p("Level", "1", "Pyramid level")]),
    s(V, "Erosion", "Erosion", W, "Take the least value in the neighborhood of each pixel.", &[NHOOD]),
    s(V, "Dilation", "Dilation", W, "Take the greatest value in the neighborhood of each pixel.", &[NHOOD]),
    s(V, "Opening", "Opening", W, "Erode, then dilate.", &[NHOOD]),
    s(V, "Closing", "Closing", W, "Dilate, then erode.", &[NHOOD]),
    s(V, "TopHat", "Top-hat", W, "Keep bright details smaller than the neighborhood.", &[NHOOD]),
    s(V, "BottomHat", "Bottom-hat", W, "Keep dark details smaller than the neighborhood.", &[NHOOD]),
    s(V, "LabelBlobs", "Label", W, "Number the connected parts of a binary image.", &[c("Connectivity", "8", "Connectivity", &["4", "8"])]),
    s(V, "BlobAnalysis", "Blob Analysis", (100.0, 80.0), "Area, centroid and bounding box of the connected parts of a binary image, and their number.", &[c("Connectivity", "8", "Connectivity", &["4", "8"]), p("MinArea", "0", "Minimum blob area"), p("MaxArea", "inf", "Maximum blob area"), c("ExcludeBorder", "off", "Leave out blobs touching the border", ONOFF), MAXN]),
    s(V, "ImageResize", "Resize", W, "Change the size of an image.", &[p("Scale", "0.5", "Factor, or [rows columns]"), HOW]),
    s(V, "ImageRotate", "Rotate", W, "Rotate an image about its centre, keeping its size.", &[c("AngleSource", "Specify via dialog", "Angle", PORT), p("Angle", "pi/6", "Angle (radians)"), HOW]),
    s(V, "ImageTranslate", "Translate", W, "Move an image down and to the right.", &[c("OffsetSource", "Specify via dialog", "Offset", PORT), p("Offset", "[1.5 2.3]", "Offset [rows columns]"), HOW]),
    s(V, "ImageWarp", "Warp", W, "Apply a geometric transformation, given as a 3-by-3 matrix that acts on columns [x; y; 1].", &[c("MatrixSource", "Specify via dialog", "Transformation matrix", PORT), p("Matrix", "[1 0.2 0; 0 1 0; 0 0 1]", "Matrix"), HOW]),
    s(V, "FFT2D", "2-D FFT", W, "Two-dimensional Fourier transform.", &[]),
    s(V, "IFFT2D", "2-D IFFT", W, "Inverse two-dimensional Fourier transform.", &[]),
    s(V, "DCT2D", "2-D DCT", W, "Two-dimensional discrete cosine transform.", &[]),
    s(V, "IDCT2D", "2-D IDCT", W, "Inverse two-dimensional discrete cosine transform.", &[]),
    s(V, "HoughTransform", "Hough Transform", (90.0, 60.0), "Find lines in a binary image: votes over angle and distance.", &[]),
    s(V, "FindLocalMaxima", "Find Local Maxima", WIDE, "Positions [row column] of the highest peaks, and their number.", &[MAXN, p("NeighborhoodSize", "[5 7]", "Neighborhood size"), p("Threshold", "10", "Threshold")]),
    s(V, "Mean2D", "2-D Mean", W, "Mean of all pixels.", &[]),
    s(V, "StandardDeviation2D", "2-D Standard Deviation", W, "Standard deviation of all pixels.", &[]),
    s(V, "Median2D", "2-D Median", W, "Median of all pixels.", &[]),
    s(V, "Minimum2D", "2-D Minimum", W, "Least pixel, and its position [row column].", &[]),
    s(V, "Maximum2D", "2-D Maximum", W, "Greatest pixel, and its position [row column].", &[]),
    s(V, "Histogram2D", "2-D Histogram", W, "Count pixels in bins between two limits.", &[p("Lower", "0", "Lower limit"), p("Upper", "1", "Upper limit"), p("NumBins", "256", "Number of bins")]),
    s(V, "PSNR", "PSNR", W, "Peak signal-to-noise ratio of two images (dB).", &[]),
    s(V, "EdgeDetection", "Edge Detection", W, "Find the edges of an intensity image.", &[c("Method", "Sobel", "Method", &["Sobel", "Prewitt", "Roberts", "Canny"]), p("Threshold", "[]", "Threshold ([] for automatic)")]),
    s(V, "CornerDetection", "Corner Detection", WIDE, "Positions [x y] of the strongest corners, and their number.", &[c("Method", "Harris corner detection (Harris & Stephens)", "Method", &["Harris corner detection (Harris & Stephens)", "Minimum eigenvalue (Shi & Tomasi)", "Local intensity comparison (Rosten & Drummond)"]), MAXN, p("Quality", "0.01", "Least quality, as a part of the best"), p("Contrast", "0.1", "Least contrast (Rosten & Drummond)")]),
    s(V, "OpticalFlow", "Optical Flow", W, "Motion between a frame and the one before, as a complex image or as squared speed.", &[c("Method", "Horn-Schunck", "Method", &["Horn-Schunck", "Lucas-Kanade"]), c("OutputMode", "Horizontal and vertical components in complex form", "Velocity output", &["Magnitude-squared", "Horizontal and vertical components in complex form"]), p("Smoothness", "1", "Smoothness factor (Horn-Schunck)"), p("Iterations", "10", "Iterations (Horn-Schunck)"), p("Threshold", "0.0039", "Noise threshold (Lucas-Kanade)")]),
    s(V, "BlockMatching", "Block Matching", W, "Motion of the blocks of the first image towards the second, as complex numbers.", &[p("BlockSize", "[17 17]", "Block size [rows columns]"), p("MaxDisplacement", "[7 7]", "Largest displacement [rows columns]"), c("Criterion", "Mean square error (MSE)", "Block matching criterion", &["Mean square error (MSE)", "Mean absolute difference (MAD)"])]),
    s(V, "TemplateMatching", "Template Matching", WIDE, "Where the second image fits best in the first: [x y] of its centre, and how well.", &[c("Metric", "Sum of absolute differences", "Match metric", &["Sum of absolute differences", "Sum of squared differences", "Normalized correlation"])]),
    s(V, "ForegroundDetector", "Foreground Detector", WIDE, "Tell moving things from a background learned as mixtures of Gaussians.", &[p("NumTrainingFrames", "40", "Training frames"), p("LearningRate", "0.005", "Learning rate"), p("MinimumBackgroundRatio", "0.7", "Minimum background ratio"), p("NumGaussians", "5", "Gaussians for each pixel"), p("InitialVariance", "'Auto'", "Initial variance")]),
    s(V, "StereoDisparity", "Stereo Disparity", W, "Shift between the images of two cameras; not a number where it is not clear.", &[p("DisparityRange", "[0 16]", "Disparity range"), p("BlockSize", "15", "Block size")]),
    s(V, "DrawShapes", "Draw Shapes", WIDE, "Draw shapes on an image: one in each row of the second input.", &[c("Shape", "Rectangles", "Shape", &["Rectangles", "Lines", "Polygons", "Circles"]), c("Fill", "off", "Fill the shapes", ONOFF), COLOR, OPACITY, p("LineWidth", "1", "Line width")]),
    s(V, "DrawMarkers", "Draw Markers", WIDE, "Draw markers on an image at the rows [x y] of the second input.", &[c("Shape", "Plus", "Shape", &["Circle", "X-mark", "Plus", "Star", "Square"]), p("Size", "3", "Size"), COLOR]),
    s(V, "InsertText", "Insert Text", WIDE, "Write on an image; with the option set, the text is a format for the numbers of a second input.", &[p("Text", "Text", "Text"), p("Location", "[1 1]", "Location [x y]"), p("Color", "'white'", "Color"), p("FontSize", "12", "Font size"), c("Variables", "off", "Variables of the text from an input", ONOFF)]),
    s(V, "Compositing", "Compositing", WIDE, "Combine two images.", &[c("Operation", "Blend", "Operation", &["Blend", "Binary mask", "Highlight selected pixels"]), p("Opacity", "0.75", "Opacity of the second image"), COLOR]),
];
/// Kind, where the original is, and its name there.
pub const SOURCES: &[(&str, &str, &str)] = &[
    ("ImageFromFile", "visionsources/Image From File", "Image From File"),
    ("ImageFromWorkspace", "visionsources/Image From\nWorkspace", "Image From Workspace"),
    ("VideoFromWorkspace", "visionsources/Video From\nWorkspace", "Video From Workspace"),
    ("FromMultimediaFile", "visionsources/From Multimedia File", "From Multimedia File"),
    ("VideoViewer", "visionsinks/Video Viewer", "Video Viewer"),
    ("ToMultimediaFile", "visionsinks/To Multimedia File", "To Multimedia File"),
    ("ColorSpaceConversion", "visionconversions/Color Space\n Conversion", "Color Space Conversion"),
    ("ImageDataTypeConversion", "visionconversions/Image Data Type\nConversion", "Image Data Type Conversion"),
    ("ImageComplement", "visionconversions/Image Complement", "Image Complement"),
    ("Autothreshold", "visionconversions/Autothreshold", "Autothreshold"),
    ("GammaCorrection", "visionconversions/Gamma Correction", "Gamma Correction"),
    ("DemosaicImage", "visionconversions/Demosaic", "Demosaic"),
    ("ContrastAdjustment", "visionanalysis/Contrast\nAdjustment", "Contrast Adjustment"),
    ("HistogramEqualization", "visionanalysis/Histogram\nEqualization", "Histogram Equalization"),
    ("FIRFilter2D", "visionfilter/2-D FIR Filter", "2-D FIR Filter"),
    ("MedianFilter2D", "visionfilter/Median Filter", "Median Filter"),
    ("Convolution2D", "visionfilter/2-D Convolution", "2-D Convolution"),
    ("Correlation2D", "visionstatistics/2-D Correlation", "2-D Correlation"),
    ("GaussianPyramid", "visiontransforms/Gaussian Pyramid", "Gaussian Pyramid"),
    ("Erosion", "visionmorphops/Erosion", "Erosion"),
    ("Dilation", "visionmorphops/Dilation", "Dilation"),
    ("Opening", "visionmorphops/Opening", "Opening"),
    ("Closing", "visionmorphops/Closing", "Closing"),
    ("TopHat", "visionmorphops/Top-hat", "Top-hat"),
    ("BottomHat", "visionmorphops/Bottom-hat", "Bottom-hat"),
    ("LabelBlobs", "visionmorphops/Label", "Label"),
    ("BlobAnalysis", "visionstatistics/Blob Analysis", "Blob Analysis"),
    ("ImageResize", "visiongeotforms/Resize", "Resize"),
    ("ImageRotate", "visiongeotforms/Rotate", "Rotate"),
    ("ImageTranslate", "visiongeotforms/Translate", "Translate"),
    ("ImageWarp", "visiongeotforms/Warp", "Warp"),
    ("FFT2D", "visiontransforms/2-D FFT", "2-D FFT"),
    ("IFFT2D", "visiontransforms/2-D IFFT", "2-D IFFT"),
    ("DCT2D", "visiontransforms/2-D DCT", "2-D DCT"),
    ("IDCT2D", "visiontransforms/2-D IDCT", "2-D IDCT"),
    ("HoughTransform", "visiontransforms/Hough Transform", "Hough Transform"),
    ("FindLocalMaxima", "visionstatistics/Find Local Maxima", "Find Local Maxima"),
    ("Mean2D", "visionstatistics/2-D Mean", "2-D Mean"),
    ("StandardDeviation2D", "visionstatistics/2-D Standard\nDeviation", "2-D Standard Deviation"),
    ("Median2D", "visionstatistics/2-D Median", "2-D Median"),
    ("Minimum2D", "visionstatistics/2-D Minimum", "2-D Minimum"),
    ("Maximum2D", "visionstatistics/2-D Maximum", "2-D Maximum"),
    ("Histogram2D", "visionstatistics/2-D Histogram", "2-D Histogram"),
    ("PSNR", "visionstatistics/PSNR", "PSNR"),
    ("EdgeDetection", "visionanalysis/Edge Detection", "Edge Detection"),
    ("CornerDetection", "visionanalysis/Corner Detection", "Corner Detection"),
    ("OpticalFlow", "visionanalysis/Optical Flow", "Optical Flow"),
    ("BlockMatching", "visionanalysis/Block Matching", "Block Matching"),
    ("TemplateMatching", "visionanalysis/Template\nMatching", "Template Matching"),
    ("DrawShapes", "visiontextngfix/Draw Shapes", "Draw Shapes"),
    ("DrawMarkers", "visiontextngfix/Draw Markers", "Draw Markers"),
    ("InsertText", "visiontextngfix/Insert Text", "Insert Text"),
    ("Compositing", "visiontextngfix/Compositing", "Compositing"),
];
/// Numbers of inputs and outputs of the kinds that do not have one of each.
pub fn ports(b: &Block) -> Option<(usize, usize)> {
    let on = |k: &str| b.on(k) as usize;
    let port = |k: &str| (b.get(k) == "Input port") as usize;
    Some(match b.kind.as_str() {
        "ImageFromFile" | "ImageFromWorkspace" | "VideoFromWorkspace" | "FromMultimediaFile" => (0, 1),
        "VideoViewer" | "ToMultimediaFile" => (1, 0),
        "Autothreshold" => (1, 1 + on("ThresholdOut")),
        "Convolution2D" | "Correlation2D" | "PSNR" | "BlockMatching" | "StereoDisparity" | "DrawShapes" | "DrawMarkers" => (2, 1),
        "BlobAnalysis" => (1, 4),
        "ImageRotate" => (1 + port("AngleSource"), 1),
        "ImageTranslate" => (1 + port("OffsetSource"), 1),
        "ImageWarp" => (1 + port("MatrixSource"), 1),
        "HoughTransform" => (1, 3),
        "FindLocalMaxima" | "CornerDetection" | "Minimum2D" | "Maximum2D" => (1, 2),
        "TemplateMatching" => (2, 2),
        "InsertText" => (1 + on("Variables"), 1),
        "Compositing" => (2 + (b.get("Operation") == "Binary mask") as usize, 1),
        _ => return None,
    })
}
/// Names of the ports, for the picture of the block.
pub fn labels(b: &Block) -> (&'static [&'static str], &'static [&'static str]) {
    match b.kind.as_str() {
        "Autothreshold" => (&[], &["BW", "Th"]),
        "BlobAnalysis" => (&["BW"], &["Area", "Centroid", "BBox", "Count"]),
        "ImageRotate" => (&["Image", "Angle"], &[]),
        "ImageTranslate" => (&["Image", "Offset"], &[]),
        "ImageWarp" => (&["Image", "TForm"], &[]),
        "HoughTransform" => (&["BW"], &["Hough", "Theta", "Rho"]),
        "FindLocalMaxima" => (&["I"], &["Idx", "Count"]),
        "CornerDetection" => (&["I"], &["Loc", "Count"]),
        "Minimum2D" | "Maximum2D" => (&[], &["Val", "Idx"]),
        "TemplateMatching" => (&["I", "T"], &["Loc", "Metric"]),
        "BlockMatching" => (&["I1", "I2"], &[]),
        "StereoDisparity" => (&["Left", "Right"], &[]),
        "DrawShapes" | "DrawMarkers" => (&["Image", "Pts"], &[]),
        "InsertText" => (&["Image", "Vars"], &[]),
        "Compositing" => (&["Image1", "Image2", "Mask"], &[]),
        _ => (&[], &[]),
    }
}
/// Takes frames, to show or write them at the end.
struct Frames {
    d: Vec<f64>,
    n: usize,
    ty: Option<Ty>,
    /// File and frames per second; without them only the last frame counts.
    file: Option<(String, f64)>,
    name: String,
    on: bool,
}
impl Kernel for Frames {
    fn ty(&mut self, _: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        let Some(t) = u[0] else { return Ok(None) };
        if t.complex || t.bus.is_some() || !(t.dims.len() < 3 || t.dims.len() == 3 && t.dims[2] == 3) {
            return err("an image has rows and columns, and 3 pages if it is in color.");
        }
        self.ty = Some(t.clone());
        Ok(Some(Ty::one()))
    }
    fn init(&mut self, _: &mut [f64]) {
        self.d.clear();
        self.n = 0;
    }
    fn held(&self) -> Held {
        Held::Jumps
    }
    fn sampled(&self) -> bool {
        self.file.is_some()
    }
    fn output(&mut self, _: &mut Ctx, _: &In, _: &mut [f64], _: &mut [f64]) -> R<()> {
        Ok(())
    }
    fn commit(&mut self, c: &mut Ctx, u: &In, _: &[f64], _: &[f64]) -> R<()> {
        if self.file.is_none() {
            self.d = u.u(0).to_vec();
        } else if c.hit {
            if self.d.len() + u.u(0).len() > 1 << 28 {
                return err("the video is too large to keep it in memory.");
            }
            self.d.extend_from_slice(u.u(0));
        }
        self.n += 1;
        Ok(())
    }
    fn finish(&mut self, it: &mut Interp) -> R<()> {
        let (Some(t), false, true) = (&self.ty, self.d.is_empty(), self.on) else { return Ok(()) };
        let d = std::mem::take(&mut self.d);
        let n = d.len() / t.len();
        let v = t.like(vec![t.rows(), t.cols(), t.dims.get(2).copied().unwrap_or(1), n]).value(&d);
        match &self.file {
            Some((f, r)) => it.call("videosave_", vec![v, f.as_str().into(), (*r).into()], 0)?,
            None => it.call("videoshow_", vec![v, self.name.as_str().into()], 0)?,
        };
        Ok(())
    }
}
pub(super) fn kernel(a: &mut Args) -> R<Option<Boxed>> {
    let b = a.b;
    let kind = b.kind.as_str();
    let file = |k: &str| b.get(k).trim_matches('\'').to_string();
    let text = |k: &str| Value::from(b.get(k));
    if matches!(kind, "VideoViewer" | "ToMultimediaFile") {
        let to = if kind == "VideoViewer" { None } else { Some((file("FileName"), a.num("FrameRate")?)) };
        return Ok(Some(Box::new(Frames { d: vec![], n: 0, ty: None, on: to.is_some() || b.on("OpenAtSimulationStart"), file: to, name: a.path.rsplit('/').next().unwrap_or("").into() })));
    }
    // Functions that remember: their text, how many outputs, and values after the inputs.
    let keeps = |a: &mut Args, src: &str, fixed: Vec<Value>| -> R<Option<Boxed>> {
        let mut f = Calls::new(crate::interp::function_from(src).map_err(|e| from(a.path, e))?, 1);
        f.fixed = fixed.into_iter().map(|v| (usize::MAX, v)).collect();
        (f.keeps, f.source) = (true, Some(src.into()));
        Ok(Some(Box::new(f)))
    };
    match kind {
        "VideoFromWorkspace" | "FromMultimediaFile" => {
            let v = if kind == "VideoFromWorkspace" { a.value("Signal")? } else { file("FileName").as_str().into() };
            let v = a.it.call("videoload_", vec![v], 1).map_err(|e| from(a.path, e))?.remove(0);
            let end = text("FormOutputAfterFinalValue");
            return keeps(a, "function y = frames_(v, e)\npersistent k\nif isempty(k), k = 0; end\nk = k + 1; n = size(v, 4); if k > n && strcmp(e, 'Repeat'), k = 1; end\ny = v(:, :, :, min(k, n)); if k > n && strcmp(e, 'Zeros'), y(:) = 0; end\nend", vec![v, end]);
        }
        "OpticalFlow" => {
            let v = vec![text("Method"), text("OutputMode"), a.value("Smoothness")?, a.value("Iterations")?, a.value("Threshold")?];
            return keeps(a, "function y = flow_(u, m, w, s, n, t)\npersistent o\nif isempty(o), if m(1) == 'H', o = opticalFlowHS('Smoothness', s, 'MaxIteration', n); else, o = opticalFlowLK('NoiseThreshold', t); end, end\nf = estimateFlow(o, u); if w(1) == 'M', y = f.Vx.^2 + f.Vy.^2; else, y = complex(f.Vx, f.Vy); end\nend", v);
        }
        "ForegroundDetector" => {
            let mut v = vec![];
            for k in ["NumTrainingFrames", "LearningRate", "MinimumBackgroundRatio", "NumGaussians", "InitialVariance"] {
                v.push(k.into());
                v.push(a.value(k)?);
            }
            return keeps(a, "function y = moving_(u, p)\npersistent o\nif isempty(o), o = vision.ForegroundDetector(p{:}); end\ny = step(o, u);\nend", vec![Value::cell_row(v)]);
        }
        _ => {}
    }
    let mut extra = vec![];
    let mut push = |v: Value| extra.push(v);
    let how = match b.get("InterpMethod") {
        "Nearest neighbor" => "nearest",
        "Bicubic" => "bicubic",
        _ => "bilinear",
    };
    let f: String = match kind {
        "ImageFromFile" => {
            let v = a.it.call("imagefile_", vec![file("FileName").as_str().into()], 1).map_err(|e| from(a.path, e))?.remove(0);
            push(v);
            "@(v) v".into()
        }
        "ImageFromWorkspace" => {
            push(a.value("Value")?);
            "@(v) v".into()
        }
        "ColorSpaceConversion" => match b.get("conversion") {
            "R'G'B' to Y'CbCr" => "@(u) rgb2ycbcr(u)",
            "Y'CbCr to R'G'B'" => "@(u) ycbcr2rgb(u)",
            "R'G'B' to HSV" => "@(u) rgb2hsv(u)",
            "HSV to R'G'B'" => "@(u) hsv2rgb(u)",
            "sR'G'B' to XYZ" => "@(u) rgb2xyz(u)",
            "XYZ to sR'G'B'" => "@(u) xyz2rgb(u)",
            "sR'G'B' to L*a*b*" => "@(u) rgb2lab(u)",
            "L*a*b* to sR'G'B'" => "@(u) lab2rgb(u)",
            _ => "@(u) rgb2gray(u)",
        }
        .into(),
        "ImageDataTypeConversion" => format!("@(u) im2{}(u)", b.get("OutputType")),
        "ImageComplement" => "@(u) imcomplement(u)".into(),
        "ContrastAdjustment" => {
            push(a.value("OutRange")?);
            if a.is("InputRange", "User-defined range") {
                push(a.value("InRange")?);
                "@(u,o,r) contrast_(u,r,o)"
            } else if b.get("InputRange").starts_with("Full") {
                "@(u,o) contrast_(u,[min(double(u(:))) max(double(u(:)))],o)"
            } else {
                push(a.value("Saturation")?);
                "@(u,o,s) contrast_(u,double(outliers_(u,s)),o)"
            }
            .into()
        }
        "HistogramEqualization" => {
            push(a.value("NumBins")?);
            if b.on("Adaptive") { "@(u,n) adapthisteq(u,'NBins',n)" } else { "@(u,n) histeq(u,n)" }.into()
        }
        "Autothreshold" => {
            push(a.value("Scale")?);
            format!("@(u,s) autothreshold_(u,s,{})", (b.get("Operator") == ">") as u8)
        }
        "GammaCorrection" => {
            push(a.value("Gamma")?);
            format!("@(u,g) imlike_(max(imunit_(u),0).^{},u)", if a.is("Operation", "Gamma") { "(1/g)" } else { "g" })
        }
        "DemosaicImage" => format!("@(u) demosaic(u,'{}')", b.get("Alignment").to_lowercase()),
        "FIRFilter2D" => {
            push(a.value("Coefficients")?);
            format!("@(u,h) imfilter(u,h{})", match b.get("PadMethod") { "Constant" => String::new(), k => format!(",'{}'", k.to_lowercase()) })
        }
        "MedianFilter2D" => {
            push(a.value("NeighborhoodSize")?);
            "@(u,n) medfilt2(u,n.*[1 1])".into()
        }
        "Convolution2D" => format!("@(u,v) conv2(double(u),double(v),'{}')", b.get("OutputSize").to_lowercase()),
        "Correlation2D" => "@(u,v) xcorr2(double(u),double(v))".into(),
        "GaussianPyramid" => {
            push(a.value("Level")?);
            format!("@(u,n) pyramid_(u,n,{})", a.is("Operation", "Expand") as u8)
        }
        "Erosion" | "Dilation" | "Opening" | "Closing" | "TopHat" | "BottomHat" => {
            push(a.value("nhood")?);
            format!("@(u,n) {}(u,n)", match kind { "Erosion" => "imerode", "Dilation" => "imdilate", "Opening" => "imopen", "Closing" => "imclose", "TopHat" => "imtophat", _ => "imbothat" })
        }
        "LabelBlobs" => format!("@(u) bwlabel(u,{})", b.get("Connectivity")),
        "BlobAnalysis" => {
            for k in ["MinArea", "MaxArea", "MaxCount"] {
                push(a.value(k)?);
            }
            format!("@(u,l,h,n) blobs_(u,l,h,n,{},{})", b.get("Connectivity"), b.on("ExcludeBorder") as u8)
        }
        "ImageResize" => {
            push(a.value("Scale")?);
            format!("@(u,s) imresize(u,s,'{how}')")
        }
        "ImageRotate" => {
            if !a.is("AngleSource", "Input port") {
                push(a.value("Angle")?);
            }
            format!("@(u,t) imrotate(u,rad2deg(t),'{how}','crop')")
        }
        "ImageTranslate" => {
            if !a.is("OffsetSource", "Input port") {
                push(a.value("Offset")?);
            }
            format!("@(u,d) shifted_(u,d,'{how}')")
        }
        "ImageWarp" => {
            if !a.is("MatrixSource", "Input port") {
                push(a.value("Matrix")?);
            }
            format!("@(u,t) warped_(u,t,'{how}')")
        }
        "FFT2D" => "@(u) complex(fft2(double(u)))".into(),
        "IFFT2D" => "@(u) complex(ifft2(double(u)))".into(),
        "DCT2D" => "@(u) dct2(u)".into(),
        "IDCT2D" => "@(u) idct2(u)".into(),
        "HoughTransform" => "@(u) hough(u)".into(),
        "FindLocalMaxima" => {
            for k in ["MaxCount", "NeighborhoodSize", "Threshold"] {
                push(a.value(k)?);
            }
            "@(u,n,s,t) localmaxima_(u,n,s,t)".into()
        }
        "Mean2D" => "@(u) mean(double(u(:)))".into(),
        "StandardDeviation2D" => "@(u) std(double(u(:)))".into(),
        "Median2D" => "@(u) median(double(u(:)))".into(),
        "Minimum2D" | "Maximum2D" => format!("@(u) extreme2_(u,{})", (kind == "Maximum2D") as u8),
        "Histogram2D" => {
            for k in ["Lower", "Upper", "NumBins"] {
                push(a.value(k)?);
            }
            "@(u,a,b,n) blockhist_(u,a,b,n)".into()
        }
        "PSNR" => "@(u,v) psnr(u,v)".into(),
        "EdgeDetection" => {
            push(a.value("Threshold")?);
            format!("@(u,t) edge(double(u),'{}',t)", b.get("Method").to_lowercase())
        }
        "CornerDetection" => {
            for k in ["MaxCount", "Quality", "Contrast"] {
                push(a.value(k)?);
            }
            format!("@(u,n,q,c) corners_(u,n,q,c,'{}')", &b.get("Method")[..1])
        }
        "BlockMatching" => {
            push(a.value("BlockSize")?);
            push(a.value("MaxDisplacement")?);
            push(text("Criterion"));
            "@(u,v,n,r,c) motion_(u,v,n,r,c)".into()
        }
        "TemplateMatching" => format!("@(u,v) template_(u,v,'{}')", b.get("Metric")),
        "StereoDisparity" => {
            push(a.value("DisparityRange")?);
            push(a.value("BlockSize")?);
            "@(u,v,r,n) double(disparityBM(u,v,'DisparityRange',r,'BlockSize',n))".into()
        }
        "DrawShapes" => {
            for k in ["Color", "Opacity", "LineWidth"] {
                push(a.value(k)?);
            }
            format!("@(u,p,c,o,w) drawrows_(u,p,'{}{}',c,o,w)", if b.on("Fill") { "filled-" } else { "" }, match b.get("Shape") { "Rectangles" => "rectangle", "Lines" => "line", "Circles" => "circle", _ => "polygon" })
        }
        "DrawMarkers" => {
            push(a.value("Size")?);
            push(a.value("Color")?);
            format!("@(u,p,s,c) drawmarks_(u,p,'{}',s,c)", b.get("Shape"))
        }
        "InsertText" => {
            push(text("Text"));
            for k in ["Location", "Color", "FontSize"] {
                push(a.value(k)?);
            }
            if b.on("Variables") { "@(u,v,t,l,c,s) insertText(u,l,sprintf(t,v),'TextColor',c,'FontSize',s,'BoxOpacity',0)" } else { "@(u,t,l,c,s) insertText(u,l,t,'TextColor',c,'FontSize',s,'BoxOpacity',0)" }.into()
        }
        "Compositing" => {
            push(a.value("Opacity")?);
            push(a.value("Color")?);
            match b.get("Operation") {
                "Binary mask" => "@(u,v,m,o,c) masked_(u,v,m)",
                "Highlight selected pixels" => "@(u,v,o,c) highlight_(u,v,c)",
                _ => "@(u,v,o,c) cast((1-o)*double(u)+o*double(v),class(u))",
            }
            .into()
        }
        _ => return Ok(None),
    };
    let mut c = Calls::formula(a.it, &f, extra).map_err(|e| from(a.path, e))?;
    c.outs = ports(b).map_or(1, |p| p.1);
    Ok(Some(Box::new(c)))
}
