use crate::doc::{self, Doc};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSColor, NSFont, NSFontAttributeName, NSForegroundColorAttributeName, NSRectFill, NSStringDrawing, NSView};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BlocLineRuler"]
    pub struct LineRuler;

    impl LineRuler {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, rect: NSRect) {
            NSColor::textBackgroundColor().setFill();
            NSRectFill(rect);
            NSColor::separatorColor().setFill();
            let b = self.bounds();
            NSRectFill(NSRect::new(NSPoint::new(b.size.width - 1.0, rect.origin.y), NSSize::new(1.0, rect.size.height)));
            if let Some(d) = doc::by_ruler(self as *const Self as *const AnyObject) {
                self.draw_numbers(&d);
            }
        }
    }
);

impl LineRuler {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(());
        unsafe { msg_send![super(this), init] }
    }

    fn font(d: &Doc) -> Retained<NSFont> {
        NSFont::monospacedDigitSystemFontOfSize_weight((d.font_size.get() - 2.0).max(9.0), unsafe {
            objc2_app_kit::NSFontWeightRegular
        })
    }

    /// Ancho necesario para el número de líneas actual.
    pub fn needed_width(d: &Doc) -> f64 {
        let digits = d.lines.borrow().len().to_string().len().max(3) as f64;
        let attrs = Self::attrs(&Self::font(d), &NSColor::secondaryLabelColor());
        let w = unsafe { NSString::from_str("8").sizeWithAttributes(Some(&attrs)) }.width;
        (digits * w + 20.0).ceil()
    }

    fn attrs(font: &NSFont, color: &NSColor) -> Retained<NSDictionary<NSString, AnyObject>> {
        let keys: [&NSString; 2] = unsafe { [NSFontAttributeName, NSForegroundColorAttributeName] };
        let vals: [&AnyObject; 2] = [font.as_ref(), color.as_ref()];
        NSDictionary::from_slices(&keys, &vals)
    }

    fn draw_numbers(&self, d: &Doc) {
        let view = &d.view;
        let (Some(lm), Some(tc)) = (unsafe { view.layoutManager() }, unsafe { view.textContainer() }) else {
            return;
        };
        let len = view.string().length();
        let origin = view.textContainerOrigin();
        let offset = self.convertPoint_fromView(NSPoint::new(0.0, 0.0), Some(view));
        let mut visible = view.visibleRect();
        visible.origin.x -= origin.x;
        visible.origin.y -= origin.y;
        let glyphs = lm.glyphRangeForBoundingRect_inTextContainer(visible, &tc);
        let chars = unsafe { lm.characterRangeForGlyphRange_actualGlyphRange(glyphs, std::ptr::null_mut()) };
        let current = d.line_of(view.selectedRange().location);
        let font = Self::font(d);
        let normal = Self::attrs(&font, &NSColor::tertiaryLabelColor());
        let strong = Self::attrs(&font, &NSColor::labelColor());
        let lines = d.lines.borrow();
        let width = self.bounds().size.width;
        let mut i = d.line_of(chars.location);
        while i < lines.len() {
            let start = lines[i];
            if start > chars.location + chars.length || start > len {
                break;
            }
            let frag = if start >= len {
                lm.extraLineFragmentRect()
            } else {
                let g = lm.glyphIndexForCharacterAtIndex(start);
                unsafe { lm.lineFragmentRectForGlyphAtIndex_effectiveRange(g, std::ptr::null_mut()) }
            };
            let label = NSString::from_str(&(i + 1).to_string());
            let attrs = if i == current { &strong } else { &normal };
            let size = unsafe { label.sizeWithAttributes(Some(attrs)) };
            let y = offset.y + origin.y + frag.origin.y + (frag.size.height - size.height) / 2.0;
            unsafe { label.drawAtPoint_withAttributes(NSPoint::new(width - size.width - 8.0, y), Some(attrs)) };
            i += 1;
        }
    }
}
