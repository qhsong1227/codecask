//! The scanner on iOS: `AVCaptureSession` with the system's own QR reader,
//! its picture filling the component's view.

use std::{cell::RefCell, sync::Arc};

use dispatch2::{DispatchQueue, DispatchRetained};
use nsh_core::JsonValue;
use nsh_platform_ios::{ComponentContext, NativeComponent};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
    runtime::ProtocolObject,
};
use objc2_av_foundation::{
    AVCaptureConnection, AVCaptureDevice, AVCaptureDeviceInput, AVCaptureMetadataOutput,
    AVCaptureMetadataOutputObjectsDelegate, AVCaptureOutput, AVCaptureSession, AVCaptureVideoPreviewLayer,
    AVLayerVideoGravityResizeAspectFill, AVMediaTypeVideo, AVMetadataMachineReadableCodeObject,
    AVMetadataObject, AVMetadataObjectTypeQRCode,
};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol};
use objc2_ui_kit::UIView;
use serde_json::json;

/// A view whose picture's layer follows its size.
pub struct PreviewIvars {
    layer: RefCell<Option<Retained<AVCaptureVideoPreviewLayer>>>,
}

define_class!(
    #[unsafe(super(UIView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = PreviewIvars]
    struct Preview;

    impl Preview {
        #[unsafe(method(layoutSubviews))]
        fn layout_subviews(&self) {
            // SAFETY: UIKit's own implementation.
            let _: () = unsafe { msg_send![super(self), layoutSubviews] };
            if let Some(layer) = &*self.ivars().layer.borrow() {
                layer.setFrame(self.bounds());
            }
        }
    }
);

impl Preview {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(PreviewIvars { layer: RefCell::new(None) });
        // SAFETY: `UIView`'s designated initializer.
        unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] }
    }
}

struct ReaderIvars {
    context: ComponentContext,
    /// The last code told, so one in view is told once.
    told: RefCell<Option<String>>,
}

define_class!(
    /// Gets the codes the session reads, on the main queue.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ReaderIvars]
    struct Reader;

    unsafe impl NSObjectProtocol for Reader {}

    unsafe impl AVCaptureMetadataOutputObjectsDelegate for Reader {
        #[unsafe(method(captureOutput:didOutputMetadataObjects:fromConnection:))]
        fn did_output(
            &self,
            _: &AVCaptureOutput,
            objects: &NSArray<AVMetadataObject>,
            _: &AVCaptureConnection,
        ) {
            for object in objects {
                let Ok(code) = object.downcast::<AVMetadataMachineReadableCodeObject>() else {
                    continue;
                };
                // SAFETY: a documented property.
                let Some(text) = (unsafe { code.stringValue() }) else { continue };
                let text = text.to_string();
                let mut told = self.ivars().told.borrow_mut();
                if told.as_ref() != Some(&text) {
                    self.ivars().context.emit("code", json!({ "text": text }));
                    *told = Some(text);
                }
                return;
            }
        }
    }
);

/// A session handed to the queue that starts and stops it.
struct Session(Retained<AVCaptureSession>);

// SAFETY: Apple documents starting and stopping a session off the main
// thread; once set up it is used only on its serial queue.
unsafe impl Send for Session {}
unsafe impl Sync for Session {}

struct Running {
    session: Arc<Session>,
    queue: DispatchRetained<DispatchQueue>,
    reader: Retained<Reader>,
}

/// The camera's view, or an empty one when there is no camera.
pub struct Scanner {
    view: Retained<Preview>,
    running: Option<Running>,
}

impl Scanner {
    pub fn new(context: ComponentContext) -> Self {
        let mtm = MainThreadMarker::new().expect("components are made on the main thread");
        let view = Preview::new(mtm);
        let running = match Self::start(&view, &context, mtm) {
            Ok(running) => Some(running),
            Err(message) => {
                context.emit("error", json!({ "message": message }));
                None
            }
        };
        Scanner { view, running }
    }

    fn start(view: &Preview, context: &ComponentContext, mtm: MainThreadMarker) -> Result<Running, String> {
        // SAFETY: AVFoundation's documented set-up of a session, on one
        // thread, each part checked before it is added.
        unsafe {
            let video = AVMediaTypeVideo.ok_or("no video")?;
            let camera = AVCaptureDevice::defaultDeviceWithMediaType(video).ok_or("no camera")?;
            let input =
                AVCaptureDeviceInput::deviceInputWithDevice_error(&camera).map_err(|e| e.to_string())?;
            let session = AVCaptureSession::new();
            if !session.canAddInput(&input) {
                return Err("the camera cannot be used".into());
            }
            session.addInput(&input);
            let output = AVCaptureMetadataOutput::new();
            if !session.canAddOutput(&output) {
                return Err("the camera reads no codes".into());
            }
            session.addOutput(&output);
            let reader = Reader::alloc(mtm)
                .set_ivars(ReaderIvars { context: context.clone(), told: RefCell::new(None) });
            let reader: Retained<Reader> = msg_send![super(reader), init];
            output.setMetadataObjectsDelegate_queue(
                Some(ProtocolObject::from_ref(&*reader)),
                Some(DispatchQueue::main()),
            );
            // Only once the output is in the session are its types known.
            let qr = AVMetadataObjectTypeQRCode;
            output.setMetadataObjectTypes(Some(&NSArray::from_slice(&[qr])));

            let layer =
                AVCaptureVideoPreviewLayer::initWithSession(AVCaptureVideoPreviewLayer::alloc(), &session);
            if let Some(fill) = AVLayerVideoGravityResizeAspectFill {
                layer.setVideoGravity(fill);
            }
            layer.setFrame(view.bounds());
            view.layer().addSublayer(&layer);
            *view.ivars().layer.borrow_mut() = Some(layer);

            // Starting blocks until the camera runs. The system pauses the
            // session in the background and resumes it by itself.
            let queue = DispatchQueue::new("authenticator.scanner", None);
            let session = Arc::new(Session(session));
            let starting = session.clone();
            queue.exec_async(move || starting.0.startRunning());
            Ok(Running { session, queue, reader })
        }
    }
}

impl NativeComponent for Scanner {
    fn view(&self) -> &UIView {
        &self.view
    }

    fn set_prop(&mut self, _: &str, _: Option<&JsonValue>) {}

    fn command(&mut self, name: &str, _: &JsonValue) {
        if let ("resume", Some(running)) = (name, &self.running) {
            running.reader.ivars().told.borrow_mut().take();
        }
    }
}

impl Drop for Scanner {
    fn drop(&mut self) {
        if let Some(Running { session, queue, .. }) = self.running.take() {
            // SAFETY: as `start`.
            queue.exec_async(move || unsafe { session.0.stopRunning() });
        }
    }
}
