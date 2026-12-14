//! The members of dotty's compiler that the `enumeratum` quirk (`vm::Quirk::Enumeratum`) answers,
//! declared to the universes macro bodies are read in.

use tasty::defn::OBJECT as OBJECT_CLASS;
use tasty::tags::OBJECT;
use tasty::{Flags, Kind, NameKind, Symbol, SymbolId, Type, TypeId, Universe};

/// Declares what `quotesImpl.ctx.settings.YretainTrees.valueIn(quotesImpl.ctx.settingsState)`
/// names, so that a macro body asking this is read, and nothing else of dotty's compiler:
///
/// ```scala
/// package scala.quoted.runtime.impl { class QuotesImpl extends Quotes { def ctx: Contexts.Context } }
/// package dotty.tools.dotc.core { object Contexts { class Context {
///   def settings: ScalaSettings; def settingsState: Settings.SettingsState } } }
/// package dotty.tools.dotc.config {
///   class ScalaSettings { def YretainTrees: Settings.Setting[Boolean] }
///   object Settings { class SettingsState; class Setting[T] { def valueIn(state: SettingsState): T } } }
/// ```
///
/// Does nothing if `u` has `QuotesImpl`, as with dotty's compiler on the class path.
pub fn declare(u: &mut Universe) {
    let quotes_impl = u.enter_package("scala.quoted.runtime.impl");
    if !u.decls_named(quotes_impl, "QuotesImpl").is_empty() {
        return;
    }
    let core = u.enter_package("dotty.tools.dotc.core");
    let config = u.enter_package("dotty.tools.dotc.config");

    let settings = object(u, config, "Settings");
    let (_, state) = class(u, settings, "SettingsState");
    let (setting, setting_type) = class(u, settings, "Setting");
    let value = define(u, setting, "T", Kind::TypeParam);
    let bounds = u.intern_type(Type::Bounds(tasty::NOTHING, tasty::ANY));
    u.set_info(value, bounds);
    let this = u.intern_type(Type::This(setting_type));
    let value = u.intern_type(Type::Sym(Some(this), value));
    let (binder, param) = (u.fresh_binder(), u.intern_name("state"));
    let value_in = u.intern_method(binder, &[(param, state)], value, false, false);
    member(u, setting, "valueIn", value_in);

    let (scala_settings, scala_settings_type) = class(u, config, "ScalaSettings");
    let boolean = u.class_ref(tasty::defn::BOOLEAN);
    let setting_of_boolean = u.intern_applied(setting_type, &[boolean]);
    member(u, scala_settings, "YretainTrees", setting_of_boolean);

    let contexts = object(u, core, "Contexts");
    let (context, context_type) = class(u, contexts, "Context");
    member(u, context, "settings", scala_settings_type);
    member(u, context, "settingsState", state);

    let (quotes_impl, _) = class(u, quotes_impl, "QuotesImpl");
    let parents = [OBJECT_CLASS, "scala.quoted.Quotes"].map(|name| u.class_ref(name));
    u.set_parents(quotes_impl, parents.to_vec());
    member(u, quotes_impl, "ctx", context_type);
}

/// Defines symbol `name` of `kind` in `owner`.
fn define(u: &mut Universe, owner: SymbolId, name: &str, kind: Kind) -> SymbolId {
    define_flagged(u, owner, name, (kind, Flags::default()))
}

/// Defines symbol `name` of `kind` with `flags` in `owner`.
fn define_flagged(u: &mut Universe, owner: SymbolId, name: &str, (kind, flags): (Kind, Flags)) -> SymbolId {
    u.define(Symbol {
        name: name.to_owned(),
        kind,
        owner: Some(owner),
        flags,
        target: None,
        is_extern: false,
        name_kind: NameKind::Simple,
        decls: Vec::new(),
        tree: None,
    })
}

/// Defines class `name` in `owner`, and gives the reference to it.
fn class(u: &mut Universe, owner: SymbolId, name: &str) -> (SymbolId, TypeId) {
    let class = define(u, owner, name, Kind::Class);
    let object = u.class_ref(OBJECT_CLASS);
    u.set_parents(class, vec![object]);
    (class, u.intern_type(Type::Sym(None, class)))
}

/// Defines object `name` in package `owner`, and gives its class.
fn object(u: &mut Universe, owner: SymbolId, name: &str) -> SymbolId {
    let flags = Flags::default().with(OBJECT);
    let class = define_flagged(u, owner, &tasty::module_class_name(name), (Kind::Class, flags));
    let parent = u.class_ref(OBJECT_CLASS);
    u.set_parents(class, vec![parent]);
    let module = define_flagged(u, owner, name, (Kind::Val, flags));
    let info = u.intern_type(Type::Sym(None, class));
    u.set_info(module, info);
    class
}

/// Defines method `name` of type `info` in class `owner`.
fn member(u: &mut Universe, owner: SymbolId, name: &str, info: TypeId) {
    let method = define(u, owner, name, Kind::Def);
    u.set_info(method, info);
    u.set_deferred(method, true);
}
