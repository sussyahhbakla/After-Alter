// BAE's window.__adobe_cep__: what CSInterface.js calls in a CEP panel.
// `BAE` holds the answers known when the page loads (host environment,
// system paths, extensions, resource bundle); everything else goes to BAE
// through `BAE.hostOrigin + "/__post"` and comes back through window.__bae_cep.
(function (BAE) {
  "use strict";
  if (window.__adobe_cep__) {
    return;
  }
  // (Not wry's window.ipc, a name a page may want. In the order they were posted: BAE
  // takes them as they come in. What a page makes of XMLHttpRequest later changes nothing.)
  var Request = window.XMLHttpRequest;
  var open = Request.prototype.open;
  var send = Request.prototype.send;
  var post = function (message) {
    var request = new Request();
    open.call(request, "POST", BAE.hostOrigin + "/__post", true);
    send.call(request, JSON.stringify(message));
  };
  var callbacks = {};
  var nextCallback = 1;
  var listeners = Object.create(null);
  var told = Object.create(null);
  var vulcanEvent = "bae.cep.vulcan";
  var environment = BAE.hostEnvironment;
  var title = BAE.title;
  var visible = BAE.visible;
  var scaleHandler = null;
  var contextCallback = null;

  // BAE routes Vulcan messages between its own pages. Advertise only
  // the host that can actually receive those messages.
  function selfEndpoint() {
    var app = JSON.parse(environment);
    return "<endPoint><appId>" + app.appId + "</appId><appVersion>" + app.appVersion + "</appVersion></endPoint>";
  }
  function matchesHost(specifier) {
    var app = JSON.parse(environment);
    var parts = specifier.split("-");
    return parts[0] === app.appId &&
      (!parts[1] || app.appVersion === parts[1] || app.appVersion.startsWith(parts[1] + ".")) &&
      (!parts[2] || app.appLocale === parts[2]);
  }

  function remember(fn) {
    if (typeof fn !== "function") {
      return 0;
    }
    var id = nextCallback++;
    callbacks[id] = fn;
    return id;
  }

  function deliver(event) {
    var list = (listeners[event.type] || []).slice();
    for (var i = 0; i < list.length; i++) {
      try {
        if (list[i].obj) {
          list[i].fn.call(list[i].obj, event);
        } else {
          list[i].fn(event);
        }
      } catch (error) {
        console.error(error);
      }
    }
  }

  // BAE calls these (WebView.evaluate_script).
  window.__bae_cep = {
    reply: function (id, result) {
      var fn = callbacks[id];
      delete callbacks[id];
      if (fn) {
        fn(result);
      }
    },
    dispatch: function (event) {
      // Keep the complete suite message (including appVersion) across the
      // CEP event transport. Delivery is local to BAE's open panels.
      if (event.type === vulcanEvent) return deliver(JSON.parse(event.data));
      // Whatever reads as JSON arrives as what it says, other text as it is (AE 26.2).
      try { event.data = JSON.parse(event.data); } catch (error) {}
      deliver(event);
    },
    environment: function (json) {
      environment = json;
    },
    scale: function (factor) {
      if (scaleHandler) {
        scaleHandler(factor);
      }
    },
    hostEvent: function (type, appId, data) {
      if (type === "com.adobe.csxs.events.WindowVisibilityChanged") visible = data;
      deliver({
        type: type,
        scope: "APPLICATION",
        appId: appId,
        extensionId: BAE.extensionId,
        data: data,
      });
    },
    contextMenu: function (id) {
      if (contextCallback) {
        contextCallback(id);
      }
    },
    // The page called what BAE has not: once for each name.
    missing: function (name) {
      if (told[name]) {
        return;
      }
      told[name] = true;
      post({ op: "pageError", message: "BAE has no " + name + ", which the page called" });
    },
  };

  // `value` in the log: an error with the place it is from, of another object what is in it
  // ("[object Object]" tells nobody what went wrong).
  function said(value) {
    var text = String(value);
    if (value && typeof value === "object" && typeof value.stack === "string") {
      var place = /[^\s\/()@]+:\d+:\d+/.exec(value.stack);
      return place && text.indexOf(place[0]) < 0 ? text + " (" + place[0] + ")" : text;
    }
    if (text !== "[object Object]") return text;
    try {
      text = JSON.stringify(value, function (key, part) {
        return part && typeof part.stack === "string" ? String(part) : typeof part === "function" ? "function" : part;
      });
    } catch (error) {
      text = "{" + Object.keys(value).join(", ") + "}";
    }
    return text.length > 300 ? text.slice(0, 300) + "…" : text;
  }

  // What goes wrong in a page reaches BAE's log (CEP's debugging console is not there): each
  // thing once, and not without end.
  var logged = {}, room = 60;
  function log(message) {
    if (logged[message] || room <= 0) return;
    logged[message] = true;
    post({ op: "pageError", message: --room ? message : message + " (no more of this page is logged)" });
  }
  window.addEventListener("error", function (event) {
    if (!event.message) return;
    var where = (event.filename || "").split("/").pop();
    log(event.message + (where ? " (" + where + ":" + event.lineno + ")" : ""));
  });
  // (A file of the page that is not there tells only its element.)
  window.addEventListener("error", function (event) {
    var from = event.target, file = from && from !== window && (from.src || from.href);
    if (typeof file === "string" && file) {
      log("<" + String(from.tagName).toLowerCase() + "> could not load " + (/^data:/.test(file) ? "its data" : file.split("/").slice(-2).join("/").slice(0, 200)));
    }
  }, true);
  // A panel that catches an error and goes on with an empty window says so in the console.
  if (window.console) ["error", "warn"].forEach(function (kind) {
    var own = console[kind];
    if (typeof own !== "function") return;
    console[kind] = function () {
      try {
        log("console." + kind + ": " + Array.prototype.map.call(arguments, said).join(" ").slice(0, 500));
      } catch (error) {} // (What cannot be made a text is not worth an error.)
      return own.apply(console, arguments);
    };
  });
  window.addEventListener("unhandledrejection", function (event) {
    log("unhandled rejection: " + said(event.reason));
  });

  // Right-click: the menu the page set, else none (CEP shows no browser
  // menu), except the text editing one in text fields. A page that handles
  // the event itself keeps it.
  window.addEventListener("contextmenu", function (event) {
    if (event.defaultPrevented) {
      return;
    }
    if (contextCallback !== null) {
      event.preventDefault();
      post({ op: "showContextMenu" });
      return;
    }
    var target = event.target;
    if (!(target && (target.isContentEditable || /^(INPUT|TEXTAREA)$/.test(target.tagName)))) {
      event.preventDefault();
    }
  });

  // Keys: as in CEP, a key pressed in a panel goes to the host (its
  // shortcuts) unless a text field or dropdown has focus or the page asked
  // for it with registerKeyEventsInterest ([{keyCode, ctrlKey, altKey,
  // shiftKey, metaKey}], keyCode the platform's: macOS virtual key codes,
  // Windows virtual-key codes).
  var keyInterest = [];
  var MAC_CODES = {
    KeyA: 0, KeyS: 1, KeyD: 2, KeyF: 3, KeyH: 4, KeyG: 5, KeyZ: 6, KeyX: 7, KeyC: 8, KeyV: 9,
    KeyB: 11, KeyQ: 12, KeyW: 13, KeyE: 14, KeyR: 15, KeyY: 16, KeyT: 17, Digit1: 18,
    Digit2: 19, Digit3: 20, Digit4: 21, Digit6: 22, Digit5: 23, Equal: 24, Digit9: 25,
    Digit7: 26, Minus: 27, Digit8: 28, Digit0: 29, BracketRight: 30, KeyO: 31, KeyU: 32,
    BracketLeft: 33, KeyI: 34, KeyP: 35, Enter: 36, KeyL: 37, KeyJ: 38, Quote: 39, KeyK: 40,
    Semicolon: 41, Backslash: 42, Comma: 43, Slash: 44, KeyN: 45, KeyM: 46, Period: 47,
    Tab: 48, Space: 49, Backquote: 50, Backspace: 51, Escape: 53, NumpadDecimal: 65,
    NumpadMultiply: 67, NumpadAdd: 69, NumLock: 71, NumpadDivide: 75, NumpadEnter: 76,
    NumpadSubtract: 78, NumpadEqual: 81, Numpad0: 82, Numpad1: 83, Numpad2: 84, Numpad3: 85,
    Numpad4: 86, Numpad5: 87, Numpad6: 88, Numpad7: 89, Numpad8: 91, Numpad9: 92, F5: 96,
    F6: 97, F7: 98, F3: 99, F8: 100, F9: 101, F11: 103, F13: 105, F14: 107, F10: 109,
    F12: 111, F15: 113, Insert: 114, Home: 115, PageUp: 116, Delete: 117, F4: 118, End: 119,
    F2: 120, PageDown: 121, F1: 122, ArrowLeft: 123, ArrowRight: 124, ArrowDown: 125,
    ArrowUp: 126,
  };
  function platformCode(event) {
    return BAE.platform === "darwin" ? MAC_CODES[event.code] : event.keyCode;
  }
  function keepsKeys(target) {
    if (!target) {
      return false;
    }
    if (target.isContentEditable || /^(TEXTAREA|SELECT)$/.test(target.tagName)) {
      return true;
    }
    return (
      target.tagName === "INPUT" &&
      !/^(button|checkbox|radio|submit|reset|image|file|range|color|hidden)$/i.test(target.type)
    );
  }
  function wanted(event) {
    var code = platformCode(event);
    return keyInterest.some(function (k) {
      var same = function (name) {
        return k[name] === undefined || !!k[name] === event[name];
      };
      return k.keyCode === code && same("ctrlKey") && same("altKey") && same("shiftKey") && same("metaKey");
    });
  }
  function onKey(event) {
    if (event.defaultPrevented || keepsKeys(event.target) || wanted(event)) {
      return;
    }
    event.preventDefault();
    event.stopImmediatePropagation();
    post({
      op: "key",
      code: event.code,
      down: event.type === "keydown",
      repeat: event.repeat,
      alt: event.altKey,
      ctrl: event.ctrlKey,
      shift: event.shiftKey,
      meta: event.metaKey,
    });
  }
  window.addEventListener("keydown", onKey, true);
  window.addEventListener("keyup", onKey, true);
  document.addEventListener(
    "focusin",
    function (event) {
      post({ op: "textFocus", on: keepsKeys(event.target) });
    },
    true
  );
  document.addEventListener(
    "focusout",
    function () {
      post({ op: "textFocus", on: false });
    },
    true
  );

  function status(data) {
    try {
      return JSON.parse(data);
    } catch (error) {
      return {};
    }
  }

  function eventData(data) {
    if (data === undefined || data === null) {
      return "";
    }
    return typeof data === "object" ? JSON.stringify(data) : String(data);
  }

  function extensionsMatching(ids) {
    if (typeof ids === "string" && ids) {
      try {
        ids = JSON.parse(ids);
      } catch (error) {
        ids = [ids];
      }
    }
    var list = BAE.extensions;
    if (Array.isArray(ids) && ids.length) {
      list = list.filter(function (e) {
        return ids.indexOf(e.id) >= 0;
      });
    }
    return JSON.stringify(list);
  }

  window.__adobe_cep__ = {
    getHostEnvironment: function () {
      return environment;
    },
    evalScript: function (script, callback) {
      post({ op: "eval", id: remember(callback), script: String(script) });
    },
    addEventListener: function (type, fn, obj) {
      (listeners[type] = listeners[type] || []).push({ fn: fn, obj: obj });
    },
    removeEventListener: function (type, fn, obj) {
      var list = listeners[type];
      if (list) {
        listeners[type] = list.filter(function (l) {
          return !(l.fn === fn && l.obj === obj);
        });
      }
    },
    dispatchEvent: function (event) {
      post({
        op: "event",
        event: {
          type: String(event.type),
          scope: event.scope || "APPLICATION",
          appId: event.appId || "",
          extensionId: event.extensionId || BAE.extensionId,
          data: eventData(event.data),
        },
      });
    },
    requestOpenExtension: function (id, params) {
      post({ op: "open", extension: String(id), params: params === undefined ? "" : String(params) });
    },
    closeExtension: function () {
      post({ op: "close" });
    },
    getExtensionId: function () {
      return BAE.extensionId;
    },
    getExtensions: function (ids) {
      return extensionsMatching(ids);
    },
    getSystemPath: function (type) {
      return BAE.systemPaths[type] || "";
    },
    getCurrentApiVersion: function () {
      return BAE.apiVersion;
    },
    initResourceBundle: function () {
      return JSON.stringify(BAE.resourceBundle);
    },
    getScaleFactor: function () {
      return window.devicePixelRatio || 1;
    },
    getMonitorScaleFactor: function () {
      return window.devicePixelRatio || 1;
    },
    setScaleFactorChangedHandler: function (handler) {
      scaleHandler = typeof handler === "function" ? handler : null;
    },
    getNetworkPreferences: function () {
      return JSON.stringify({ isAppOnline: true, isUserOnline: true, isAdminOnline: true });
    },
    getCurrentImsUserId: function () {
      return "";
    },
    dumpInstallationInfo: function () {
      return "";
    },
    resizeContent: function (width, height) {
      post({ op: "resize", width: Number(width), height: Number(height) });
    },
    registerKeyEventsInterest: function (json) {
      try {
        keyInterest = json ? JSON.parse(json) : [];
      } catch (error) {
        keyInterest = [];
      }
      if (!Array.isArray(keyInterest)) {
        keyInterest = [];
      }
      return true;
    },
    getHostCapabilities: function () {
      return JSON.stringify({
        EXTENDED_PANEL_MENU: true,
        EXTENDED_PANEL_ICONS: true,
        DELEGATE_APE_ENGINE: false,
        SUPPORT_HTML_EXTENSIONS: true,
        DISABLE_FLASH_EXTENSIONS: true,
      });
    },
    invokeSync: function (command, data) {
      var s;
      switch (command) {
        case "vulcanGetSelfEndPoint":
          return selfEndpoint();
        case "vulcanGetEndPoints":
          return JSON.stringify([selfEndpoint()]);
        case "vulcanGetTargetSpecifiers":
          return JSON.stringify(["aftereffects"]);
        case "vulcanGetTargetSpecifiersEx": {
          var app = JSON.parse(environment);
          return JSON.stringify([app.appId + "-" + app.appVersion + "-" + app.appLocale]);
        }
        case "vulcanIsAppRunning":
        case "vulcanIsAppInstalled":
        case "vulcanGetAppPath":
        case "vulcanIsAppRunningEx":
        case "vulcanIsAppInstalledEx":
        case "vulcanGetAppPathEx": {
          var target = JSON.parse(data);
          var local = target.productSAPCodeSpecifier ? matchesHost(target.productSAPCodeSpecifier)
            : matchesHost(String(target.targetSpecifier).replace(/^aftereffects(?=-|$)/i, "AEFT"));
          return JSON.stringify({ result: command.startsWith("vulcanGetAppPath") ? (local ? BAE.execPath : "") : local });
        }
        case "vulcanLaunchApp":
        case "vulcanLaunchAppEx":
          return JSON.stringify({ result: false });
        case "vulcanDispatchMessage":
          window.__adobe_cep__.dispatchEvent({
            type: vulcanEvent, scope: "GLOBAL", data: JSON.parse(data).vulcanMessage,
          });
          return "";
        case "setPanelFlyoutMenu":
          post({ op: "flyout", xml: String(data) });
          return "";
        case "updatePanelMenuItem":
          s = status(data);
          post({ op: "flyoutItem", label: String(s.menuItemLabel), enabled: !!s.enabled, checked: !!s.checked });
          return "true";
        case "updateContextMenuItem":
          s = status(data);
          post({ op: "contextItem", id: String(s.menuItemID), enabled: !!s.enabled, checked: !!s.checked });
          return "true";
        case "isWindowVisible":
          return String(visible);
        case "getWindowTitle":
          return title;
        case "setWindowTitle":
          title = String(data);
          post({ op: "title", title: title });
          return "";
        default:
          window.__bae_cep.missing("invokeSync(\"" + command + "\")");
          return "";
      }
    },
    invokeAsync: function (command, data, callback, obj) {
      // A listener is a subscription, not a one-shot completion. An
      // unsolicited empty message can make a panel restart on every load.
      if (command === "vulcanAddMessageListener" || command === "vulcanRemoveMessageListener") {
        var method = command === "vulcanAddMessageListener" ? "addEventListener" : "removeEventListener";
        window.__adobe_cep__[method](JSON.parse(data).type, callback, obj);
        return;
      }
      if (command === "setContextMenu" || command === "setContextMenuByJSON") {
        contextCallback = typeof callback === "function" ? callback : function () {};
        post({ op: "contextMenu", menu: String(data), json: command === "setContextMenuByJSON" });
        return;
      }
      window.__bae_cep.missing("invokeAsync(\"" + command + "\")");
      if (typeof callback === "function") {
        setTimeout(function () {
          callback("");
        }, 0);
      }
    },
    // The system's own certificates decide, and the page is not asked.
    registerInvalidCertificateCallback: function () {},
    // AE's look follows its page by itself; BAE's pages hear of it in an event.
    autoThemeColorChange: function () {},
    analyticsLogging: function () {},
    loadSnapshot: function () {},
  };
  // Nobody is signed in to Adobe here: what asks for the account gets no answer.
  [
    "imsConnect", "imsDisconnect", "imsFetchAccessToken", "imsFetchAccounts", "imsSetProxyCredentials",
    "nglImsFetchAccessToken", "nglImsFetchProfile", "showAAM",
  ].forEach(function (name) {
    window.__adobe_cep__[name] = function () {
      window.__bae_cep.missing("__adobe_cep__." + name);
      return "";
    };
  });
})(BAE_CONSTANTS);
