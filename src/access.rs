// Tells screen readers what's on screen: every button, tab, switch and line of text, by name.
use crate::{app::{Act, APP}, gfx::R};
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::ClientToScreen, System::Com::SAFEARRAY, UI::{Accessibility::*, WindowsAndMessaging::{PostMessageW, WM_APP}}}};

/// One thing on screen. `key` stays the same while the thing does.
pub struct Node { pub key: i32, pub name: String, pub at: R, pub act: Option<Act>, pub state: Option<bool>, pub usable: bool, pub focused: bool, pub seen: bool }
fn nodes() -> Vec<Node> { APP.with(|a| a.try_borrow().ok().and_then(|a| a.as_ref().map(|a| a.nodes())).unwrap_or_default()) }
fn scale() -> f64 { APP.with(|a| a.try_borrow().ok().and_then(|a| a.as_ref().map(|a| a.scale as f64)).unwrap_or(1.0)) }
fn gone<T>() -> Result<T> { Err(Error::from_hresult(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32))) }
fn none<T>() -> Result<T> { Err(Error::empty()) }

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot)]
struct Root(HWND);
#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IInvokeProvider, IToggleProvider, ISelectionItemProvider)]
struct Part(HWND, i32);

pub fn answer(h: HWND, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe { let p: IRawElementProviderSimple = Root(h).into(); UiaReturnRawElementProvider(h, wp, lp, &p) } }
pub fn moved_focus(h: HWND) { unsafe { if UiaClientsAreListening().as_bool() { if let Some(n) = nodes().iter().find(|n| n.focused) { let p: IRawElementProviderSimple = Part(h, n.key).into(); let _ = UiaRaiseAutomationEvent(&p, UIA_AutomationFocusChangedEventId); } } } }
/// What to do for a press that came from a screen reader.
pub fn find(key: i32) -> Option<Act> { nodes().into_iter().find(|n| n.key == key && n.usable).and_then(|n| n.act) }

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> { Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading) }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> { none() }
    fn GetPropertyValue(&self, p: UIA_PROPERTY_ID) -> Result<VARIANT> { Ok(if p == UIA_NamePropertyId { VARIANT::from("Shorts Counter") } else { VARIANT::default() }) }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> { unsafe { UiaHostProviderFromHwnd(self.0) } }
}
impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> { let n = nodes(); let k = if d == NavigateDirection_FirstChild { n.first() } else if d == NavigateDirection_LastChild { n.last() } else { None }; match k { Some(k) => Ok(Part(self.0, k.key).into()), None => none() } }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> { none() }
    fn BoundingRectangle(&self) -> Result<UiaRect> { Ok(UiaRect::default()) }   // Windows knows where the window is
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> { none() }
    fn SetFocus(&self) -> Result<()> { Ok(()) }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> { Ok(Root(self.0).into()) }
}
impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let mut o = POINT::default(); unsafe { let _ = ClientToScreen(self.0, &mut o); } let s = scale(); let (x, y) = (((x - o.x as f64) / s) as f32, ((y - o.y as f64) / s) as f32);
        match nodes().iter().rev().find(|n| n.seen && n.at.has(x, y)) { Some(n) => Ok(Part(self.0, n.key).into()), None => Ok(Root(self.0).into()) }
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> { match nodes().iter().find(|n| n.focused) { Some(n) => Ok(Part(self.0, n.key).into()), None => none() } }
}
impl Part { fn me(&self) -> Result<Node> { nodes().into_iter().find(|n| n.key == self.1).map_or_else(gone, Ok) } fn press(&self) -> Result<()> { unsafe { PostMessageW(self.0, WM_APP + 1, WPARAM(self.1 as u32 as usize), LPARAM(0)) } } }
impl IRawElementProviderSimple_Impl for Part_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> { Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading) }
    fn GetPatternProvider(&self, p: UIA_PATTERN_ID) -> Result<IUnknown> {
        let n = self.me()?; let switch = matches!(n.act, Some(Act::Start | Act::Small));
        if (p == UIA_InvokePatternId && n.act.is_some() && n.state.is_none()) || (p == UIA_TogglePatternId && switch) || (p == UIA_SelectionItemPatternId && n.state.is_some() && !switch) { let u: IRawElementProviderSimple = Part(self.0, self.1).into(); u.cast() } else { none() }
    }
    fn GetPropertyValue(&self, p: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let n = self.me()?; #[allow(non_upper_case_globals)]
        Ok(match p {
            UIA_NamePropertyId => VARIANT::from(n.name.as_str()),
            UIA_ControlTypePropertyId => VARIANT::from(match (&n.act, n.state) { (None, _) => UIA_TextControlTypeId, (Some(Act::Start | Act::Small), _) => UIA_CheckBoxControlTypeId, (Some(Act::Tab(_)), _) => UIA_TabItemControlTypeId, (Some(Act::Dim), _) => UIA_SliderControlTypeId, (Some(Act::Link(_)), _) => UIA_HyperlinkControlTypeId, (_, Some(_)) => UIA_RadioButtonControlTypeId, _ => UIA_ButtonControlTypeId }.0),
            UIA_IsEnabledPropertyId => VARIANT::from(n.usable), UIA_IsKeyboardFocusablePropertyId => VARIANT::from(n.act.is_some() && n.usable), UIA_HasKeyboardFocusPropertyId => VARIANT::from(n.focused), UIA_IsOffscreenPropertyId => VARIANT::from(!n.seen), UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => VARIANT::from(true),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> { none() }
}
impl IRawElementProviderFragment_Impl for Part_Impl {
    fn Navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> {
        if d == NavigateDirection_Parent { return Ok(Root(self.0).into()) } let v = nodes(); let Some(i) = v.iter().position(|n| n.key == self.1) else { return gone() };
        let k = if d == NavigateDirection_NextSibling { v.get(i + 1) } else if d == NavigateDirection_PreviousSibling { i.checked_sub(1).and_then(|i| v.get(i)) } else { None }; match k { Some(k) => Ok(Part(self.0, k.key).into()), None => none() }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        unsafe { use windows::Win32::System::{Ole::{SafeArrayCreateVector, SafeArrayPutElement}, Variant::VT_I4}; let a = SafeArrayCreateVector(VT_I4, 0, 2); for (i, v) in [UiaAppendRuntimeId as i32, self.1].iter().enumerate() { SafeArrayPutElement(a, &(i as i32), v as *const i32 as *const _)?; } Ok(a) }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> { let n = self.me()?; let mut o = POINT::default(); unsafe { let _ = ClientToScreen(self.0, &mut o); } let s = scale(); Ok(UiaRect { left: o.x as f64 + n.at.x as f64 * s, top: o.y as f64 + n.at.y as f64 * s, width: n.at.w as f64 * s, height: n.at.h as f64 * s }) }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> { none() }
    fn SetFocus(&self) -> Result<()> { unsafe { PostMessageW(self.0, WM_APP + 2, WPARAM(self.1 as u32 as usize), LPARAM(0)) } }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> { Ok(Root(self.0).into()) }
}
impl IInvokeProvider_Impl for Part_Impl { fn Invoke(&self) -> Result<()> { self.press() } }
impl IToggleProvider_Impl for Part_Impl { fn Toggle(&self) -> Result<()> { self.press() } fn ToggleState(&self) -> Result<ToggleState> { Ok(if self.me()?.state == Some(true) { ToggleState_On } else { ToggleState_Off }) } }
impl ISelectionItemProvider_Impl for Part_Impl {
    fn Select(&self) -> Result<()> { self.press() } fn AddToSelection(&self) -> Result<()> { self.press() } fn RemoveFromSelection(&self) -> Result<()> { Ok(()) }
    fn IsSelected(&self) -> Result<BOOL> { Ok((self.me()?.state == Some(true)).into()) } fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> { none() }
}
