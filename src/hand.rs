//! Follows the player's hand with the webcam. Pictures are examined on this
//! computer and thrown away; they are never saved or sent anywhere.

use macroquad::prelude::Vec2;

/// What the camera knows about the player's hand.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Hand {
    /// The camera is not in use.
    #[default]
    Off,
    /// Waiting for permission or the first picture.
    Starting,
    /// The camera works but sees no hand.
    Missing,
    /// `pos` goes from (0, 0) at the top left to (1, 1) at the bottom right,
    /// mirrored so that moving right increases x. `time` is when the picture
    /// was taken, in seconds. `pinch` is the gap between the tips of thumb and
    /// index finger compared to the palm, if both can be seen.
    Seen {
        pos: Vec2,
        time: f32,
        pinch: Option<f32>,
    },
    Failed(&'static str),
}

#[cfg(target_os = "macos")]
pub use macos::HandCamera;

#[cfg(not(target_os = "macos"))]
pub use unsupported::HandCamera;

#[cfg(not(target_os = "macos"))]
mod unsupported {
    use super::Hand;

    /// Hand tracking uses macOS frameworks, so elsewhere it only reports that.
    pub struct HandCamera;

    impl HandCamera {
        /// One, so that turning the camera on explains why it can't work.
        pub fn count() -> usize {
            1
        }

        pub fn start(_index: usize) -> Self {
            Self
        }

        pub fn hand(&self) -> Hand {
            Hand::Failed("Hand control needs a Mac")
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::{
        sync::{
            Arc, Mutex,
            mpsc::{self, Receiver, Sender},
        },
        thread,
        time::Instant,
    };

    use block2::RcBlock;
    use dispatch2::DispatchQueue;
    use macroquad::prelude::{Vec2, vec2};
    use objc2::{
        AnyThread, DefinedClass, define_class, msg_send,
        rc::Retained,
        runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject},
    };
    use objc2_av_foundation::*;
    use objc2_core_media::CMSampleBuffer;
    use objc2_foundation::{NSArray, NSDictionary};
    use objc2_vision::*;

    use super::Hand;

    /// Joints less certain than this are ignored.
    const MIN_CONFIDENCE: f32 = 0.3;

    /// Finds the middle of the most visible hand in a picture, and its pinch.
    fn find_hand(handler: &VNImageRequestHandler) -> Option<(Vec2, Option<f32>)> {
        // SAFETY: plain calls on objects used by this thread only.
        unsafe {
            let request = VNDetectHumanHandPoseRequest::new();
            request.setMaximumHandCount(1);
            let requests = NSArray::from_slice(&[request.as_ref() as &VNRequest]);
            handler.performRequests_error(&requests).ok()?;
            let hand = request.results()?.firstObject()?;
            // Vision measures from the bottom left and doesn't mirror.
            let joint = |name| {
                let point = hand.recognizedPointForJointName_error(name).ok()?;
                (point.confidence() >= MIN_CONFIDENCE)
                    .then(|| vec2(1.0 - point.x() as f32, 1.0 - point.y() as f32))
            };
            // Pictures are wider than high, so measure both ways alike.
            let distance = |a, b| {
                let gap: Vec2 = joint(a)? - joint(b)?;
                Some((gap * vec2(4.0 / 3.0, 1.0)).length())
            };
            let pinch = distance(
                VNHumanHandPoseObservationJointNameThumbTip,
                VNHumanHandPoseObservationJointNameIndexTip,
            )
            .zip(distance(
                VNHumanHandPoseObservationJointNameWrist,
                VNHumanHandPoseObservationJointNameMiddleMCP,
            ))
            .map(|(gap, palm)| gap / palm.max(0.01));
            // The palm moves more steadily than the fingers.
            let palm = [
                VNHumanHandPoseObservationJointNameWrist,
                VNHumanHandPoseObservationJointNameIndexMCP,
                VNHumanHandPoseObservationJointNameMiddleMCP,
                VNHumanHandPoseObservationJointNameLittleMCP,
            ];
            let points: Vec<Vec2> = palm.into_iter().filter_map(joint).collect();
            let sum: Vec2 = points.iter().sum();
            (!points.is_empty()).then(|| (sum / points.len() as f32, pinch))
        }
    }

    struct FrameState {
        hand: Arc<Mutex<Hand>>,
        started: Instant,
    }

    define_class!(
        // SAFETY: NSObject has no subclassing requirements and there is no Drop.
        #[unsafe(super(NSObject))]
        #[name = "RustArcadeFrameReader"]
        #[ivars = FrameState]
        struct FrameReader;

        unsafe impl NSObjectProtocol for FrameReader {}

        unsafe impl AVCaptureVideoDataOutputSampleBufferDelegate for FrameReader {
            #[unsafe(method(captureOutput:didOutputSampleBuffer:fromConnection:))]
            unsafe fn frame(
                &self,
                _output: &AVCaptureOutput,
                sample: &CMSampleBuffer,
                _connection: &AVCaptureConnection,
            ) {
                let time = self.ivars().started.elapsed().as_secs_f32();
                // SAFETY: the buffer is valid during this call, and the
                // dictionary is empty so its types don't matter.
                let handler = unsafe {
                    VNImageRequestHandler::initWithCMSampleBuffer_options(
                        VNImageRequestHandler::alloc(),
                        sample,
                        &NSDictionary::new(),
                    )
                };
                let hand = match find_hand(&handler) {
                    Some((pos, pinch)) => Hand::Seen { pos, time, pinch },
                    None => Hand::Missing,
                };
                *self.ivars().hand.lock().unwrap() = hand;
            }
        }
    );

    impl FrameReader {
        fn new(hand: Arc<Mutex<Hand>>) -> Retained<Self> {
            let this = Self::alloc().set_ivars(FrameState {
                hand,
                started: Instant::now(),
            });
            // SAFETY: NSObject's init has this signature.
            unsafe { msg_send![super(this), init] }
        }
    }

    /// Every camera, with the system's preferred one first.
    fn cameras() -> Vec<Retained<AVCaptureDevice>> {
        // SAFETY: plain queries. The media type is missing only on systems
        // without AVFoundation.
        unsafe {
            let Some(video) = AVMediaTypeVideo else {
                return Vec::new();
            };
            #[allow(deprecated)] // The replacement needs a list of device types.
            let mut all = AVCaptureDevice::devicesWithMediaType(video).to_vec();
            if let Some(first) = AVCaptureDevice::defaultDeviceWithMediaType(video) {
                all.sort_by_key(|d| d.uniqueID() != first.uniqueID());
            }
            all
        }
    }

    /// Asks the player for permission if they haven't answered before.
    fn allowed() -> bool {
        let (answer, answered) = mpsc::channel();
        let handler = RcBlock::new(move |yes: Bool| {
            let _ = answer.send(yes.as_bool());
        });
        // SAFETY: the handler only uses a channel, so any thread may call it.
        unsafe {
            let Some(video) = AVMediaTypeVideo else {
                return false;
            };
            AVCaptureDevice::requestAccessForMediaType_completionHandler(video, &handler);
        }
        answered.recv().unwrap_or(false)
    }

    /// Runs the camera until `stop` is closed.
    fn run(index: usize, hand: &Arc<Mutex<Hand>>, stop: &Receiver<()>) -> Result<(), &'static str> {
        if !allowed() {
            return Err("Allow the camera in System Settings > Privacy");
        }
        // The player may have left while the question was open.
        if stop.try_recv() == Err(mpsc::TryRecvError::Disconnected) {
            return Ok(());
        }
        let cameras = cameras();
        let camera = cameras.get(index).ok_or("No camera found")?;
        const BUSY: &str = "The camera could not be opened";
        // SAFETY: the session is set up, started and stopped on this thread,
        // and the reader is kept until after it stops.
        unsafe {
            let session = AVCaptureSession::new();
            let input = AVCaptureDeviceInput::deviceInputWithDevice_error(camera).map_err(|_| BUSY)?;
            if !session.canAddInput(&input) {
                return Err(BUSY);
            }
            session.addInput(&input);
            // Small pictures are enough and quicker to examine.
            if session.canSetSessionPreset(AVCaptureSessionPreset640x480) {
                session.setSessionPreset(AVCaptureSessionPreset640x480);
            }
            let output = AVCaptureVideoDataOutput::new();
            output.setAlwaysDiscardsLateVideoFrames(true);
            let reader = FrameReader::new(hand.clone());
            let queue = DispatchQueue::new("rust-arcade.hand", None);
            output.setSampleBufferDelegate_queue(
                Some(ProtocolObject::from_ref(&*reader)),
                Some(&queue),
            );
            if !session.canAddOutput(&output) {
                return Err(BUSY);
            }
            session.addOutput(&output);
            session.startRunning();
            let _ = stop.recv();
            session.stopRunning();
            output.setSampleBufferDelegate_queue(None, None);
        }
        Ok(())
    }

    /// A running webcam. Dropping it turns the camera off.
    pub struct HandCamera {
        hand: Arc<Mutex<Hand>>,
        _stop: Sender<()>,
    }

    impl HandCamera {
        /// Number of cameras; at least one, so a missing camera is reported.
        pub fn count() -> usize {
            cameras().len().max(1)
        }

        /// Starts camera number `index` in the background.
        pub fn start(index: usize) -> Self {
            let hand = Arc::new(Mutex::new(Hand::Starting));
            let (stop, stopped) = mpsc::channel();
            let shared = hand.clone();
            thread::spawn(move || {
                if let Err(reason) = run(index, &shared, &stopped) {
                    *shared.lock().unwrap() = Hand::Failed(reason);
                }
            });
            Self { hand, _stop: stop }
        }

        pub fn hand(&self) -> Hand {
            *self.hand.lock().unwrap()
        }
    }

    /// Finds a hand in an encoded picture, for trying the detector on photos.
    #[cfg(test)]
    fn find_hand_in_file(path: &str) -> Option<(Vec2, Option<f32>)> {
        let data = objc2_foundation::NSData::with_bytes(&std::fs::read(path).unwrap());
        let handler = VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            &data,
            &NSDictionary::new(),
        );
        find_hand(&handler)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_picture_without_hands_has_no_hand() {
            assert_eq!(find_hand_in_file("screenshots/menu.png"), None);
        }

        /// `HAND_PHOTO=photo.jpg cargo test photo -- --ignored --nocapture`
        #[test]
        #[ignore = "needs a photo of a hand"]
        fn finds_the_hand_in_a_photo() {
            let path = std::env::var("HAND_PHOTO").expect("set HAND_PHOTO");
            for _ in 0..3 {
                let start = Instant::now();
                let hand = find_hand_in_file(&path);
                println!("{hand:?} in {:?}", start.elapsed());
                assert!(hand.is_some());
            }
        }
    }
}
