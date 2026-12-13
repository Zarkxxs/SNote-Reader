slint::slint! {
    import { ScrollView, ListView, Slider } from "std-widgets.slint";
    export struct Bookmark {page:int, title:string}
    export struct DriveRow { name:string, detail:string, folder:bool, index:int, cached:bool }
    export struct Sheet { top: float, tall: float, pixels: image, ready: bool, label: string }
    global Colors {
        in-out property <bool> dark: false;
        out property <color> surface: dark ? #222330 : #ffffff;
        out property <color> desk: dark ? #14151f : #f0f1f7;
        out property <color> fg: dark ? #f3f2ff : #27253c;
        out property <color> muted: dark ? #c0bfd6 : #64627d;
        out property <color> stroke: dark ? #3b3c50 : #dedfea;
        out property <color> hover: dark ? #3d365f : #edeaff;
        out property <color> accent: dark ? #b4a4ff : #6044cf;
    }
    export struct InkSwatch {code:int,paint:color}
    component Dot inherits Rectangle {
        in property <color> paint;
        in property <bool> active;
        callback pick();
        width:30px;height:30px;border-radius:15px;
        border-width:2px;border-color:active ? Colors.accent : pad.has-hover ? Colors.muted : transparent;
        Rectangle { width:22px;height:22px;border-radius:11px;background:root.paint;border-width:1px;border-color:#878799; }
        pad := TouchArea {mouse-cursor:pointer; clicked=>{root.pick();}}
    }
    component Action inherits Rectangle {
        in property <string> label;
        in property <bool> selected;
        in property <bool> enabled: true;
        in property <bool> primary;
        callback hit();
        height: 34px;
        width: max(34px, caption.preferred-width + 19px);
        border-radius: 7px;
        background: primary ? (pad.has-hover ? #5234c7 : #684cdc) : selected || (pad.has-hover && enabled) ? Colors.hover : transparent;
        opacity: enabled ? 1 : 0.38;
        caption := Text {
            text: root.label;
            horizontal-alignment: center;
            vertical-alignment: center;
            color: root.primary ? white : root.selected ? Colors.accent : Colors.fg;
            font-weight: 600;
            font-size: 13px;
        }
        pad := TouchArea {
            enabled: root.enabled;
            mouse-cursor: pointer;
            clicked => { root.hit(); }
        }
        accessible-role: button;
        accessible-label: label;
        accessible-action-default => { root.hit(); }
    }
    component ThemeButton inherits Rectangle {
        callback clicked();
        height:34px; width:34px; border-radius:8px;
        background:theme-area.has-hover ? Colors.hover : transparent;
        accessible-role:button;
        accessible-label:Colors.dark ? "Switch to light theme" : "Switch to dark theme";
        accessible-action-default => {root.clicked();}
        if Colors.dark: Rectangle {
            x:11px; y:11px; width:12px; height:12px;
            background:#ffd277; border-radius:6px;
            for ray in [{x:0,y:-10},{x:7,y:-7},{x:10,y:0},{x:7,y:7},
                        {x:0,y:10},{x:-7,y:7},{x:-10,y:0},{x:-7,y:-7}]: Rectangle {
                x:4.5px + ray.x * 1px; y:4.5px + ray.y * 1px;
                width:3px; height:3px; border-radius:1.5px; background:#ffd277;
            }
        }
        if !Colors.dark: Rectangle {
            x:7px; y:8px; width:19px; height:19px;
            background:Colors.accent; border-radius:10px;
            Rectangle {
                x:6px; y:-3px; width:17px; height:17px; border-radius:9px;
                background:theme-area.has-hover ? Colors.hover : Colors.surface;
            }
        }
        theme-area := TouchArea {mouse-cursor:pointer;clicked=>{root.clicked();}}
    }
    component Entry inherits Rectangle {
        in-out property<string> value <=> field.text;
        in property<string> hint;
        callback accepted();
        height:34px; border-radius:6px; background:Colors.desk;
        border-width:1px;border-color:field.has-focus ? Colors.accent : Colors.stroke;
        if root.value == "": Text { x:9px;width:parent.width - 18px;color:Colors.muted; text:root.hint;vertical-alignment:center;font-size:13px;overflow:elide;}
        field := TextInput {
            x:9px;width:parent.width - 18px; height:parent.height;
            color:Colors.fg;vertical-alignment:center;font-size:13px;single-line:true;
            accepted=>{root.accepted();}
        }
    }
    component MenuItem inherits Rectangle {
        in property<string> label;
        in property<bool> selected;
        in property<bool> compact;
        in property<bool> bookmark;
        callback activate();
        height:38px; border-radius:8px;
        background: selected ? Colors.hover : hover.has-hover ? Colors.desk : Colors.surface;
        property<color> ink: selected ? Colors.accent : Colors.muted;
        if !bookmark: Rectangle {
            x:10px;y:13px;width:18px;height:13px;background:root.ink;border-radius:2px;
            Rectangle {x:0px;y:-3px;width:9px;height:5px;background:root.ink;border-radius:2px;}
            Rectangle {x:2px;y:3px;width:14px;height:1px;background:Colors.surface;}
        }
        if bookmark: Rectangle {
            x:12px;y:10px;width:14px;height:18px;background:root.ink;border-radius:2px;
            for n in [0,1,2,3,4]: Rectangle {x:6px - n*1px;y:13px + n*1px;width:2px + 2px*n;height:1px;background:root.background;}
        }
        if !compact: Text {
            x:39px;width:parent.width - 44px;text:root.label;color:root.ink;
            font-size:14px;font-weight:600;vertical-alignment:center;
        }
        accessible-role:button;
        accessible-label:label;
        accessible-action-default=>{root.activate();}
        hover := TouchArea {mouse-cursor:pointer;clicked=>{root.activate();}}
    }
    component Divider inherits Rectangle { width: 1px; height: 34px; background: Colors.stroke; }
    export component Reader inherits Window {
        title: file == "" ? "SNote Reader" : file + "   ·   SNote Reader";
        icon: @image-url("../branding/desktop.png");
        preferred-width: 1120px;
        preferred-height: 790px;
        min-width: 805px;
        min-height: 460px;
        default-font-family: "Segoe UI";
        background: Colors.desk;
        in-out property <bool> dark <=> Colors.dark;
        in-out property <bool> continuous: true;
        in-out property <int> zoom: 100;
        in-out property <int> mode: 0;
        in property <bool> pdf;
        in property <string> file;
        in property <string> message;
        in property <int> page: 1;
        in property <int> total;
        in property <[Sheet]> sheets;
        in property <float> paper-width;
        in property <float> paper-height;
        in property <bool> marked;
        in property <[Bookmark]> markers;
        in-out property <bool> expanded:true;
        in-out property <bool> bookmarks-view:false;
        in-out property <int> renaming:0;
        in-out property <string> draft;
        callback rename-bookmark(int,string);
        callback delete-bookmark(int);
        in-out property <int> deleting;
        function toggle-sidebar(){root.deleting=0;root.expanded=!root.expanded;keys.focus();}
        function show-section(bookmarks:bool){root.deleting=0;root.bookmarks-view=bookmarks;root.expanded=true;keys.focus();}
        out property <float> view-w: scroll.visible-width / 1px;
        out property <float> view-h: scroll.visible-height / 1px;
        in-out property <length> offset-y <=> scroll.viewport-y;
        in-out property <length> offset-x <=> scroll.viewport-x;
        in property <bool> signed-in;
        in property <bool> busy;
        in property <bool> cancellable;
        in property <string> email;
        in property <string> cloud-status;
        in property <float> progress: -1;
        in property <[DriveRow]> entries;
        in property <string> folder-name;
        in property <bool> in-folder;
        in-out property <string> search;
        in-out property <string> edit-value;
        in-out property <string> edit-label;
        in-out property <int> edit-index:-1;
        in-out property <int> selection:-1;
        in property <[string]> import-files;
        in property <[string]> destinations;
        in-out property <string> destination;
        in-out property <bool> create-folder;
        in-out property <string> new-folder;
        in-out property <string> import-error;
        in-out property <bool> settings-open;
        in-out property <string> download-path;
        in-out property <bool> custom-downloads;
        in-out property <bool> saving-location;
        in-out property <string> location-status;
        callback cloud(string,int);
        callback choose();
        callback go(int);
        callback mark();
        callback zoom-by(int);
        callback toggle();
        callback style-page();
        in-out property <bool> ink-open;
        in-out property <bool> swap-mode;
        in-out property <int> ink-source;
        in-out property <int> ink-target;
        in-out property <int> ink-width:100;
        in-out property <[InkSwatch]> inks;
        in-out property <[InkSwatch]> targets;
        callback ink-action(int);
        function step(n: int) { root.go(root.page + n); }
        forward-focus: keys;
        keys := FocusScope {
            key-pressed(e) => {
                if root.settings-open {
                    if e.text==Key.Escape {root.settings-open=false;}
                    return accept;
                }
                if root.import-files.length>0 {
                    if e.text==Key.Escape {root.cloud("cancel-import",-1);}
                    return accept;
                }
                if e.modifiers.control && (e.text == "o" || e.text == "O") { root.choose(); return accept; }
                if e.modifiers.control && (e.text == "b" || e.text == "B") {root.toggle-sidebar();return accept;}
                if root.total == 0 { return reject; }
                if e.text == Key.LeftArrow || e.text == Key.PageUp { root.step(-1); return accept; }
                if e.text == Key.RightArrow || e.text == Key.PageDown { root.step(1); return accept; }
                if e.text == Key.Home { root.go(1); return accept; }
                if e.text == Key.End { root.go(root.total); return accept; }
                if e.text == Key.UpArrow || e.text == Key.DownArrow {
                    root.offset-y = max(min(0px,scroll.visible-height - scroll.viewport-height), min(0px,root.offset-y + (e.text == Key.UpArrow ? 64px : -64px)));
                    return accept;
                }
                if e.text == "+" || e.text == "=" {root.zoom-by(10); return accept;}
                if e.text == "-" {root.zoom-by(-10); return accept;}
                if e.text == "0" {root.zoom-by(0); return accept;}
                if e.modifiers.control && e.text == "d" {root.mark(); return accept;}
                return reject;
            }
        }
        VerticalLayout {
            spacing: 1px;
            Rectangle {
                height: 60px;
                background: Colors.surface;
                HorizontalLayout {
                    padding-top: 13px; padding-bottom:13px; padding-left: 18px;
                    padding-right: 16px;
                    spacing: 10px;
                    Rectangle {
                        width:30px;height:34px;
                        Image { width:30px;height:30px;y:2px;source:root.icon; }
                    }
                    Text {height:34px; vertical-alignment:center; text: "SNote Reader"; color: Colors.fg; font-size: 16px; font-weight: 700;}
                    if root.file != "": Divider {}
                    Text { height:34px;vertical-alignment:center;text: root.file; color: Colors.muted; overflow: elide; horizontal-stretch: 1; font-size: 14px; }
                    Action {label:"Settings";hit=>{keys.focus();root.location-status="";root.settings-open=true;}}
                    ThemeButton {clicked=>{root.dark=!root.dark;}}
                    Action {label: "Open file"; primary: true; hit => {root.choose();}}
                }
            }
            if root.total > 0: Rectangle {
                height: 51px;
                background: Colors.surface;
                HorizontalLayout {
                    padding-top:8px; padding-bottom:9px; padding-left: 12px; padding-right: 12px; spacing: 3px;
                    Action { label: root.marked ? "Saved" : "Save page"; selected: root.marked; hit => {root.mark();} }
                    Divider {}
                    Action {label:"‹"; enabled: root.page > 1; hit => {root.step(-1);}}
                    Rectangle {
                        width: 48px; height: 30px; border-radius: 6px; border-width: 1px;
                        border-color: input.has-focus ? Colors.accent : Colors.stroke;
                        input := TextInput {
                            text: root.page;
                            color: Colors.fg;
                            font-size: 13px;
                            horizontal-alignment: center; vertical-alignment: center;
                            input-type: number;
                            accepted => { root.go(self.text.to-float()); self.text = root.page; keys.focus(); }
                            changed has-focus => { if self.has-focus {self.select-all();} else { self.text = root.page; } }
                        }
                        changed-page := Text {visible:false; text: root.page; changed text => {input.text = self.text;} }
                    }
                    Text {height:34px;vertical-alignment:center;text:" / " + root.total; color:Colors.muted; font-size:13px;}
                    Action {label:"›"; enabled:root.page < root.total; hit => {root.step(1);}}
                    Rectangle {horizontal-stretch:1;}
                    Action { label:"Page"; selected:!root.continuous; hit => {if root.continuous {root.toggle();}} }
                    Action { label:"Continuous"; selected:root.continuous; hit => {if !root.continuous {root.toggle();}} }
                    Rectangle {horizontal-stretch:1;}
                    if !root.pdf: Action {label:"Ink";selected:root.ink-open;hit=>{root.ink-open=!root.ink-open;}}
                    if !root.pdf: Action {label:root.mode == 0 ? "Original" : root.mode == 1 ? "Light page" : "Dark page";hit => {root.style-page();}}
                    Divider {}
                    Action {label:"−"; enabled:root.zoom > 30; hit => {root.zoom-by(-10);}}
                    Action {label:root.zoom + "%";hit => {root.zoom-by(0);}}
                    Action {label:"+";enabled:root.zoom < 400;hit => {root.zoom-by(10);}}
                }
            }
            if root.ink-open && !root.pdf && root.total > 0: Rectangle {
                height:96px;background:Colors.surface;
                VerticalLayout {
                    padding-left:16px;padding-right:16px;padding-bottom:6px;
                    HorizontalLayout {
                        spacing:8px;alignment:center;
                        Text {text:"Ink width";color:Colors.fg;vertical-alignment:center;}
                        Slider {width:210px;minimum:50;maximum:250;step:5;value:root.ink-width;changed(v)=>{root.ink-width=round(v);root.ink-action(-2);}}
                        Text {width:46px;text:root.ink-width+"%";color:Colors.fg;vertical-alignment:center;}
                        Rectangle {width:42px;Rectangle {height:root.ink-width * 0.03px;border-radius:4px;background:Colors.fg;}}
                        Rectangle {width:16px;}
                        Action {label:"Replace";selected:!root.swap-mode;hit=>{root.swap-mode=false;root.ink-action(-4);}}
                        Action {label:"Swap";selected:root.swap-mode;hit=>{root.swap-mode=true;root.ink-action(-4);}}
                        Action {label:"Reset all";hit=>{root.ink-action(-1);}}
                    }
                    if root.inks.length==0: Text {text:"No ink colors found in this note";color:Colors.muted;horizontal-alignment:center;}
                    if root.inks.length>0: HorizontalLayout {
                        spacing:8px;
                        Text {text:"Original";color:Colors.muted;vertical-alignment:center;}
                        ScrollView {
                            horizontal-stretch:1;viewport-width:max(self.visible-width,root.inks.length * 32px);
                            for item[i] in root.inks: Dot {x:i*32px;y:2px;paint:item.paint;active:root.ink-source==item.code;pick=>{root.ink-source=item.code;root.ink-action(-4);}}
                        }
                        Text {text:root.swap-mode ? "Swap with" : "Change to";color:Colors.muted;vertical-alignment:center;}
                        ScrollView {
                            horizontal-stretch:3;viewport-width:max(self.visible-width,root.targets.length * 32px);
                            for item[i] in root.targets: Dot {x:i*32px;y:2px;paint:item.paint;active:root.ink-target==item.code;pick=>{root.ink-action(item.code);}}
                        }
                        Action {label:"Restore";enabled:root.ink-target!=root.ink-source;hit=>{root.ink-action(-3);}}
                    }
                }
            }
            HorizontalLayout {
                Rectangle {
                    width:root.expanded ? 324px : 56px;background:Colors.surface;
                    VerticalLayout {
                        padding:9px;spacing:4px;
                        HorizontalLayout {
                            height:38px;padding-left:root.expanded ? 9px : 0px;
                            if root.expanded: Text {
                                text:"Library";color:Colors.fg;font-size:15px;font-weight:700;
                                horizontal-stretch:1;vertical-alignment:center;
                                horizontal-alignment:left;
                            }
                            Rectangle {
                                width:38px;height:38px;border-radius:8px;
                                accessible-role:button;
                                accessible-label:root.expanded ? "Collapse sidebar" : "Expand sidebar";
                                accessible-action-default=>{root.toggle-sidebar();}
                                background:menu-toggle.has-hover ? Colors.hover : transparent;
                                Rectangle {
                                    x:10px;y:11px;width:18px;height:16px;border-radius:3px;
                                    border-color:Colors.muted;border-width:1.5px;
                                    Rectangle {x:5px;y:1px;width:1.5px;height:14px;background:Colors.muted;}
                                    if root.expanded: Rectangle {x:2px;y:2px;width:3px;height:12px;background:Colors.accent;border-radius:1px;}
                                }
                                menu-toggle:=TouchArea {mouse-cursor:pointer;clicked=>{root.toggle-sidebar();}}
                            }
                        }
                        MenuItem {label:"Google Drive";compact:!root.expanded;selected:!root.bookmarks-view;activate=>{root.show-section(false);}}
                        MenuItem {label:"Bookmarks";compact:!root.expanded;bookmark:true;selected:root.bookmarks-view;activate=>{root.show-section(true);}}
                        if !root.expanded: Rectangle {vertical-stretch:1;}
                        if root.expanded: Rectangle {height:1px;background:Colors.stroke;}
                        if root.expanded && !root.bookmarks-view: VerticalLayout {
                            padding:4px;spacing:8px;
                        if !root.signed-in: VerticalLayout {
                            spacing:12px;
                            Text {vertical-stretch:0;text:"Sign in to open your SNote Reader library and keep downloaded notes available offline.";wrap:word-wrap;color:Colors.muted;font-size:14px;}
                            HorizontalLayout {height:34px;alignment:start;
                                Action {label:"Connect Google Drive"; primary:true;enabled:!root.busy;hit=>{root.cloud("connect",-1);}}
                            }
                            Rectangle {vertical-stretch:1;}
                        }
                        if root.signed-in: HorizontalLayout {
                            height:34px;spacing:4px;
                            Text {text:root.email;color:Colors.muted;font-size:12px;overflow:elide;vertical-alignment:center;horizontal-stretch:1;}
                            Action {label:"Sync";enabled:!root.busy;hit=>{root.cloud("sync",-1);}}
                            Action {label:"Sign out";enabled:!root.busy;hit=>{root.cloud("logout",-1);}}
                        }
                        if root.signed-in: Entry {value<=>root.search;hint:root.in-folder ? "Search this folder" : "Search all notes and folders";}
                        if root.signed-in: HorizontalLayout {
                            height:34px;spacing:4px;
                            if root.in-folder: Action {label:"Back";hit=>{root.cloud("back",-1);}}
                            Text {text:root.folder-name;color:Colors.fg;font-size:13px;font-weight:600;vertical-alignment:center;overflow:elide;horizontal-stretch:1;}
                            if !root.in-folder: Action {label:"+ Folder";enabled:!root.busy;hit=>{root.cloud("folder",-1);}}
                            Action {label:"Import files";primary:true;enabled:!root.busy;hit=>{keys.focus();root.cloud("upload",-1);}}
                        }
                        if root.edit-label!="": VerticalLayout {
                            vertical-stretch:0;alignment:start;spacing:5px;
                            Text {vertical-stretch:0;text:root.edit-label;color:Colors.fg;font-size:13px;wrap:word-wrap;}
                            Entry {value<=>root.edit-value;hint:"Enter a name";accepted=>{root.cloud("submit",root.edit-index);}}
                            HorizontalLayout {height:34px;alignment:end;spacing:5px;
                                Action {label:"Cancel";hit=>{root.edit-label="";}}
                                Action {label:"Save";primary:true;enabled:!root.busy;hit=>{root.cloud("submit",root.edit-index);}}
                            }
                        }
                        if root.signed-in && root.entries.length==0: Text {height:20px;text: root.search!="" ? "No matching items" : "No notes here yet";color:Colors.muted;font-size:13px;}
                        if root.signed-in: ListView {
                            vertical-stretch:1;
                            for entry in root.entries: Rectangle {
                                height:root.selection==entry.index ? 91px : 55px;
                                border-radius:7px;
                                background:root.selection==entry.index ? Colors.desk : tap.has-hover ? Colors.hover : transparent;
                                Rectangle {x:9px;y:13px;width:5px;height:27px;border-radius:2px;background:entry.folder ? #e4ac45 : entry.cached ? #289b78 : #8267e6;}
                                Text {x:23px;y:7px;height:21px;width:parent.width - 73px;overflow:elide;text:entry.name;font-size:13px;font-weight:600;color:Colors.fg;}
                                Text {x:23px;y:29px;height:18px;width:parent.width - 73px;overflow:elide;text:entry.detail;font-size:12px;color:Colors.muted;}
                                tap := TouchArea {height:54px;width:parent.width - 47px;enabled:!root.busy;mouse-cursor:pointer;clicked=>{root.cloud("open",entry.index);}}
                                Action {x:parent.width - 46px;y:9px;label:"•••";enabled:!root.busy;hit=>{root.selection=root.selection==entry.index ? -1 : entry.index;root.edit-label="";}}
                                if root.selection==entry.index: HorizontalLayout {
                                    y:53px;height:34px;alignment:center;spacing:2px;
                                    Action {label:"Rename";enabled:!root.busy;hit=>{root.cloud("rename",entry.index);}}
                                    if !entry.folder: Action {label:"Move";enabled:!root.busy;hit=>{root.cloud("move",entry.index);}}
                                    Action {label:"Trash";enabled:!root.busy;hit=>{root.cloud("trash",entry.index);}}
                                }
                            }
                        }
                        if root.progress>=0: Rectangle {
                            height:6px;background:Colors.stroke;border-radius:3px;
                            Rectangle {x:0px;height:100%;width:parent.width * root.progress;background:Colors.accent;border-radius:3px;}
                        }
                        if root.cloud-status!="": Text {vertical-stretch:0;text:root.cloud-status;color:Colors.muted;wrap:word-wrap;font-size:12px;max-height:72px;overflow:elide;}
                        if root.cancellable: Action {label:"Cancel";hit=>{root.cloud("cancel",-1);}}
                        }
                        if root.expanded && root.bookmarks-view: VerticalLayout {
                            padding:5px;spacing:8px;
                            Text {text:root.total>0 ? root.file : "No document open"; overflow:elide; color:Colors.muted; font-size:13px; height:28px;vertical-alignment:center;}
                            if root.markers.length == 0: Text {
                                text: root.total==0 ? "Open a document to see its bookmarks." : "Use Save page or Ctrl+D to bookmark the current page.";
                                wrap:word-wrap; color:Colors.muted; font-size:13px;
                            }
                            if root.renaming>0: VerticalLayout {
                                height:101px;spacing:6px;
                                Text {height:20px;vertical-alignment:center;text:"Rename bookmark · Page " + root.renaming; color:Colors.fg;font-size:13px;font-weight:600;}
                                Rectangle {
                                    height:35px;background:Colors.desk;border-radius:6px;border-width:1px;border-color:Colors.accent;

                                    name-input:=TextInput {
                                        x:9px;width:parent.width - 18px;height:parent.height;vertical-alignment:center;
                                        single-line:true;color:Colors.fg;font-size:13px;text<=>root.draft;
                                        accepted=>{keys.focus();root.rename-bookmark(root.renaming,root.draft);}
                                        key-pressed(e)=>{if e.text==Key.Escape {keys.focus();root.renaming=0;return accept;}return reject;}
                                    }
                                }
                                HorizontalLayout {
                                    height:34px;spacing:5px;
                                    Action {label:"Reset name";hit=>{keys.focus();root.rename-bookmark(root.renaming,"");}}
                                    Rectangle {horizontal-stretch:1;}
                                    Action {label:"Cancel";hit=>{keys.focus();root.renaming=0;}}
                                    Action {label:"Save";primary:true;hit=>{keys.focus();root.rename-bookmark(root.renaming,root.draft);}}
                                }
                            }
                            ListView {
                                vertical-stretch:1;
                                for m in root.markers: Rectangle {
                                    height:55px;border-radius:7px;
                                    background:root.page==m.page ? Colors.hover : jump.has-hover ? Colors.desk : transparent;
                                    Text {x:10px;y:7px;height:20px;width:parent.width - 153px;overflow:elide;
                                        text:m.title;color:root.page==m.page ? Colors.accent : Colors.fg;font-size:14px;font-weight:600;}
                                    Text {x:10px;y:28px;height:17px;width:parent.width - 153px;overflow:elide;
                                        text:root.deleting==m.page ? "Delete bookmark?" : "Page "+m.page+" of "+root.total;color:Colors.muted;font-size:12px;}
                                    jump:=TouchArea {x:0px;width:parent.width - 145px;mouse-cursor:pointer;clicked=>{root.deleting=0;root.go(m.page);keys.focus();}}
                                    HorizontalLayout {
                                        x:parent.width - 145px;y:10px;width:142px;height:34px;alignment:end;spacing:1px;
                                        Action {label:root.deleting==m.page ? "Cancel" : "Rename";hit=>{
                                            if root.deleting==m.page {root.deleting=0;} else {root.deleting=0;root.draft=m.title;root.renaming=m.page;}
                                        }}
                                        Action {label:root.deleting==m.page ? "Confirm" : "Delete";selected:root.deleting==m.page;hit=>{
                                            if root.deleting==m.page {keys.focus();root.delete-bookmark(m.page);} else {root.deleting=m.page;}
                                        }}
                                    }
                                }
                            }
                        }
                    }
                }
                Rectangle {
                    horizontal-stretch: 1;
                    clip: true;
                    scroll := ScrollView {
                        visible:root.total>0;
                        mouse-drag-pan-enabled:true;
                        viewport-width:max(self.visible-width,root.paper-width * 1px + 32px);
                        viewport-height:max(self.visible-height,root.paper-height * 1px);
                        for sheet in root.sheets: Rectangle {
                            x:(scroll.viewport-width - self.width)/2;
                            y:sheet.top * 1px;
                            width:root.paper-width * 1px;
                            height:sheet.tall * 1px;
                            background:Colors.surface;
                            clip:true;
                            if sheet.ready: Image {x:0px;y:0px;width:100%;height:100%;source:sheet.pixels; image-fit:fill;}
                            if !sheet.ready: Text { y:24px; height: 30px; text:sheet.label; color:Colors.muted; horizontal-alignment:center; }
                        }
                    }
                    if root.total == 0: VerticalLayout {
                        alignment:center; spacing:14px;
                        HorizontalLayout {alignment:center; Rectangle {
                            width:84px; height:104px; border-radius:10px; background:#7459e2;
                            Rectangle {x:12px;width:3px;height:100%;background:#5035b4;}
                            Rectangle {x:24px;y:28px;width:48px;height:32px;border-radius:4px;background:#faf9ff;
                                Rectangle {x:8px;y:10px;width:32px;height:3px;background:#b3a7ec;}
                                Rectangle {x:8px;y:18px;width:20px;height:3px;background:#b3a7ec;}
                            }
                            Rectangle {x:60px;y:0px;width:10px;height:20px;background:#ffd37c;}
                        }}
                        Text { text: "Open a note"; font-weight:700; font-size:26px; color:Colors.fg; horizontal-alignment:center; }
                        Text { text:"Read Samsung Notes exports and PDFs on this PC."; font-size:14px; color:Colors.muted;horizontal-alignment:center; }
                        HorizontalLayout {alignment:center; Action {label:"Browse files";primary:true;hit=>{root.choose();}}}
                    }
                }
            }
            if root.message != "": Rectangle {
                height:36px; background:Colors.surface;
                Text {x:14px;width:parent.width - 28px;text:root.message; color:Colors.fg; overflow:elide; font-size:13px;}
            }
        }
        if root.settings-open: Rectangle {
            x:0px;y:0px;width:100%;height:100%;background:#10102088;
            TouchArea {clicked=>{root.settings-open=false;}}
            Rectangle {
                width:510px;height:306px;background:Colors.surface;border-radius:14px;border-color:Colors.stroke;border-width:1px;
                TouchArea {}
                VerticalLayout {
                    padding:22px;spacing:9px;
                    Text {text:"Settings";color:Colors.fg;font-size:21px;font-weight:700;height:30px;}
                    Text {text:"Google Drive downloads";color:Colors.fg;font-size:15px;font-weight:600;height:24px;}
                    Rectangle {
                        background:Colors.desk;border-radius:7px;height:58px;
                        Text {x:10px;width:parent.width - 20px;height:parent.height;vertical-alignment:center;
                            text:root.download-path=="" ? "Location unavailable" : root.download-path;
                            wrap:char-wrap;overflow:elide;font-size:13px;color:Colors.fg;}
                    }
                    Text {text:"New downloads go into a separate subfolder for each account. Existing offline files stay available in their original folders.";color:Colors.muted;wrap:word-wrap;font-size:13px;height:41px;}
                    Text {text:root.saving-location ? "Checking folder..." : root.location-status;color:Colors.muted;wrap:word-wrap;font-size:13px;overflow:elide;vertical-stretch:1;}
                    HorizontalLayout {
                        spacing:6px;height:34px;
                        Action {label:"Choose folder";primary:true;enabled:!root.busy && root.download-path!="";hit=>{root.cloud("downloads",-1);}}
                        Action {label:"Use default";enabled:root.custom-downloads && !root.busy;hit=>{root.cloud("default-downloads",-1);}}
                        Rectangle {horizontal-stretch:1;}
                        Action {label:"Done";hit=>{root.settings-open=false;}}
                    }
                }
            }
        }
        if root.import-files.length>0: Rectangle {
            x:0px;y:0px;width:100%;height:100%;background:#10102088;
            TouchArea {}
            Rectangle {
                width:500px;height:min(478px,root.height - 24px);
                background:Colors.surface;border-radius:14px;border-color:Colors.stroke;border-width:1px;
                VerticalLayout {
                    padding:20px;spacing:9px;
                    Text {text:"Import to Google Drive";color:Colors.fg;font-size:20px;font-weight:700;height:28px;}
                    Text {text:root.import-files.length==1 ? "1 file selected" : root.import-files.length + " files selected";font-weight:600;color:Colors.muted;font-size:13px;height:19px;}
                    Rectangle {
                        height:root.import-files.length==1 ? 41px : root.import-files.length==2 ? 70px : 99px;background:Colors.desk;border-radius:7px;
                        ListView {
                            x:10px;y:5px;width:parent.width - 20px;height:parent.height - 10px;
                            for filename in root.import-files: Rectangle {
                                height:29px;
                                Text {x:0px;width:parent.width;text:filename;overflow:elide;color:Colors.fg;vertical-alignment:center;font-size:13px;}
                            }
                        }
                    }
                    HorizontalLayout {
                        height:34px;spacing:6px;
                        Action {label:"Existing folder";selected:!root.create-folder;hit=>{root.create-folder=false;root.import-error="";}}
                        Action {label:"New folder";selected:root.create-folder;hit=>{root.create-folder=true;root.import-error="";}}
                        Rectangle {horizontal-stretch:1;}
                    }
                    if !root.create-folder: ListView {
                        vertical-stretch:1;
                        for folder in root.destinations: Rectangle {
                            height:35px;border-radius:6px;
                            background:root.destination==folder ? Colors.hover : pick.has-hover ? Colors.desk : Colors.surface;
                            Rectangle {
                                x:10px;y:10px;width:15px;height:15px;border-radius:8px;border-width:1px;
                                border-color:root.destination==folder ? Colors.accent : Colors.muted;
                                if root.destination==folder: Rectangle {x:3px;y:3px;width:9px;height:9px;border-radius:5px;background:Colors.accent;}
                            }
                            Text {x:34px;width:parent.width - 42px;text:folder=="" ? "My library (unfiled)" : folder;overflow:elide;
                                color:root.destination==folder ? Colors.accent : Colors.fg;vertical-alignment:center;font-size:14px;}
                            pick:=TouchArea {mouse-cursor:pointer;clicked=>{root.destination=folder;root.import-error="";}}
                        }
                    }
                    if root.create-folder: VerticalLayout {
                        spacing:6px;
                        Text {text:"New folder in My library";color:Colors.muted;font-size:13px;height:20px;}
                        Rectangle {
                            height:38px;background:Colors.desk;border-radius:7px;border-width:1px;border-color:Colors.accent;
                            if root.new-folder=="": Text { x:10px;color:Colors.muted;vertical-alignment:center;text:"Folder name";font-size:14px;}
                            folder-input:=TextInput {
                                text<=>root.new-folder;single-line:true;vertical-alignment:center;color:Colors.fg;
                                font-size:14px;x:10px;width:parent.width - 20px;height:parent.height;
                                edited=>{root.import-error="";}
                                accepted=>{root.cloud("confirm-import",-1);}
                                key-pressed(e)=>{if e.text==Key.Escape {root.cloud("cancel-import",-1);return accept;} return reject;}
                            }
                        }
                        Rectangle {vertical-stretch:1;}
                    }
                    Text {
                        height:34px;font-size:13px;wrap:word-wrap;overflow:elide;
                        color:root.import-error!="" ? (root.dark ? #ffacba : #af2045) : Colors.muted;
                        text:root.import-error!="" ? root.import-error : root.create-folder ? "The folder will be created when you import." :
                            "Destination: " + (root.destination=="" ? "My library (unfiled)" : root.destination);
                    }
                    HorizontalLayout {
                        height:34px;spacing:10px;alignment:end;
                        Action {label:"Cancel";hit=>{root.cloud("cancel-import",-1);}}
                        Action {label:root.create-folder ? "Create and import" : "Import";primary:true;enabled:!root.create-folder || root.new-folder!="";hit=>{root.cloud("confirm-import",-1);}}
                    }
                }
            }
        }
    }
}
