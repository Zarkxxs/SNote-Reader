slint::slint! {
    import { Palette, ScrollView, ListView, Slider } from "std-widgets.slint";
    export struct Card {title:string,detail:string,kind:string,index:int,saved:bool,preview:image,ready:bool}
    export global Icons { pure callback image-for(string,color,int) -> image; }
    component Glyph inherits Rectangle {
        in property<string> shape;
        in property<color> tint:Colors.fg;
        width:18px;height:18px;
        Image {
            width:18px;height:18px;
            // Google Drive's product mark keeps its original colors in every theme.
            source:root.shape=="drive" ? @image-url("icons/drive.png") : Icons.image-for(root.shape,root.tint,round(18px / 1phx));
        }
    }
    component Tool inherits Rectangle {
        in property<string> shape;
        in property<string> label;
        in property<bool> active;
        in property<bool> available:true;
        callback hit();
        width:34px;height:34px;border-radius:6px;
        accessible-role:button;accessible-label:label;
        accessible-action-default=>{if root.available {root.hit();}}
        background:active||mouse.has-hover ? Colors.hover : transparent;
        opacity:available ? 1 : 0.35;
        in property<bool> illustrated:false;
        in property<color> paint:Colors.fg;
        if !root.illustrated:Glyph {shape:root.shape;tint:root.active ? Colors.accent : Colors.fg;}
        if root.illustrated:Image {width:28px;height:28px;source:Icons.image-for(root.shape,root.paint,round(28px/1phx));}
        mouse:=TouchArea {enabled:root.available;mouse-cursor:pointer;clicked=>{root.hit();}}
    }
    component Nav inherits Rectangle {
        in property<string> label;
        in property<string> shape;
        in property<bool> selected;
        callback hit();
        height:40px;border-radius:6px;
        background:selected ? Colors.hover : hover.has-hover ? Colors.stroke : transparent;
        accessible-role:button;accessible-label:label;accessible-action-default=>{root.hit();}
        Glyph {x:12px;shape:root.shape;tint:root.selected ? Colors.accent : Colors.fg;}
        Text {x:43px;width:parent.width - 50px;vertical-alignment:center;font-size:14px;font-weight:root.selected ? 600 : 400;
              color:root.selected ? Colors.accent : Colors.fg;text:root.label;overflow:elide;}
        hover:=TouchArea {mouse-cursor:pointer;clicked=>{root.hit();}}
    }
    export struct Bookmark {page:int, title:string}
    export struct DriveRow { name:string, detail:string, folder:bool, index:int, cached:bool }
    export struct Sheet { number:int, original-ink:image, handwriting:image, top: float, tall: float, pixels: image, ready: bool, label: string }
    global Colors {
        in-out property <int> theme: 0;
        in-out property <int> hue: 0;
        out property <bool> dark: theme == 2 || (theme == 0 && Palette.color-scheme == ColorScheme.dark);
        out property <[string]> names: ["Purple", "Blue", "Teal", "Green", "Orange", "Rose"];
        out property <[color]> paints: dark ? [#b4a4ff,#90baff,#58d6c7,#91d69c,#ffad8d,#ff9fb9] : [#6044cf,#205cc5,#007267,#28733a,#b94220,#b52856];
        out property <color> surface: dark ? #232428 : #ffffff;
        out property <color> desk: dark ? #17181b : #f3f4f6;
        out property <color> fg: dark ? #f5f5f7 : #24252b;
        out property <color> muted: dark ? #bfc1cb : #616470;
        out property <color> stroke: dark ? #404249 : #dedfe4;
        out property <color> hover: accent.mix(surface, dark ? 0.16 : 0.08);
        out property <color> accent: paints[hue];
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
        background: primary ? (pad.has-hover ? Colors.accent.darker(0.10) : Colors.accent) : selected || (pad.has-hover && enabled) ? Colors.hover : transparent;
        opacity: enabled ? 1 : 0.38;
        caption := Text {
            text: root.label;
            horizontal-alignment: center;
            vertical-alignment: center;
            color: root.primary ? (Colors.dark ? #15151c : white) : root.selected ? Colors.accent : Colors.fg;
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
    component ChoiceRow inherits Rectangle {
        in property<string> caption;
        in property<[string]> options;
        in property<int> current;
        callback pick(int);
        height:62px;
        Text {x:3px;y:0px;height:18px;text:root.caption;font-size:12px;font-weight:600;color:Colors.muted;vertical-alignment:center;}
        Rectangle {
            x:0px;y:24px;width:100%;height:38px;background:Colors.desk;border-radius:8px;
            HorizontalLayout {
                padding:3px;spacing:3px;
                for option[i] in root.options: Rectangle {
                    horizontal-stretch:1;
                    border-radius:6px;
                    background:i==root.current ? Colors.surface : hit.has-hover ? Colors.hover : transparent;
                    border-width:1px;border-color:i==root.current ? Colors.stroke : transparent;
                    accessible-role:button;accessible-label:root.caption+" "+option;
                    accessible-action-default=>{root.pick(i);}
                    Text {
                        width:100%;text:option;horizontal-alignment:center;vertical-alignment:center;
                        font-size:13px;font-weight:i==root.current ? 600 : 400;
                        color:i==root.current ? Colors.accent : Colors.fg;
                    }
                    hit:=TouchArea {mouse-cursor:pointer;clicked=>{root.pick(i);}}
                }
            }
        }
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
    component Divider inherits Rectangle { width: 1px; height: 34px; background: Colors.stroke; }
    export struct InkHSV { h:float, s:float, v:float }
    export global InkColors {
        pure callback hsv(int) -> InkHSV;
        pure callback rgb(float,float,float) -> int;
        pure callback paint(int) -> color;
        pure callback hex(int) -> string;
        pure callback parse(string) -> int;
    }
    component InkGrid inherits ScrollView {
        in property<[InkSwatch]> entries;
        in property<int> selected;
        callback choose(int);
        viewport-width:self.visible-width;
        viewport-height:max(self.visible-height,ceil(root.entries.length / 8)*34px);
        for item[i] in root.entries: Dot {
            x:mod(i,8)*36px;y:floor(i / 8)*34px;
            paint:item.paint;active:root.selected==item.code;pick=>{root.choose(item.code);}
        }
    }
    component CustomInk inherits Rectangle {
        in property<int> initial;
        callback apply(int);
        callback cancel();
        private property<float> hue:InkColors.hsv(initial).h;
        private property<float> saturation:InkColors.hsv(initial).s;
        private property<float> brightness:InkColors.hsv(initial).v;
        private property<int> code:InkColors.parse(field.text);
        function update-field(){ field.text=InkColors.hex(InkColors.rgb(hue,saturation,brightness)); }
        Text {x:0px;width:100%;y:0px;height:22px;text:"Pick a color";font-weight:600;color:Colors.fg;}
        Rectangle {
            y:36px;height:154px;width:100%;background:@linear-gradient(90deg,white,InkColors.paint(InkColors.rgb(root.hue,1,1)));
            Rectangle {background:@linear-gradient(180deg,#0000,#000f);}
            Rectangle {
                x:parent.width * root.saturation - 6px;y:parent.height * (1 - root.brightness) - 6px;
                width:12px;height:12px;border-radius:6px;border-width:2px;border-color:white;
                drop-shadow-blur:3px;drop-shadow-color:black;
            }
            TouchArea {
                pointer-event(e)=>{if e.kind==PointerEventKind.down {self.select-color();}}
                moved=>{if self.pressed {self.select-color();}}
                function select-color(){
                    root.saturation=clamp(self.mouse-x/self.width,0,1);
                    root.brightness=1 - clamp(self.mouse-y/self.height,0,1);
                    root.update-field();
                }
            }
        }
        Rectangle {
            y:210px;height:16px;border-radius:8px;
            background:@linear-gradient(90deg,#f00,#ff0,#0f0,#0ff,#00f,#f0f,#f00);
            Rectangle {x:root.hue / 360 * parent.width - 6px;width:12px;height:22px;border-width:2px;border-radius:5px;border-color:white;drop-shadow-blur:3px;drop-shadow-color:black;}
            TouchArea {
                pointer-event(e)=>{if e.kind==PointerEventKind.down {self.select-hue();}}
                moved=>{if self.pressed {self.select-hue();}}
                function select-hue(){root.hue=clamp(self.mouse-x/self.width,0,1)*360;root.update-field();}
            }
        }
        Rectangle {x:0px;y:248px;width:40px;height:36px;border-radius:7px;border-width:1px;border-color:Colors.stroke;background:InkColors.paint(root.code<0 ? root.initial : root.code);}
        Rectangle {
            x:50px;y:248px;width:parent.width - 50px;height:36px;border-radius:7px;
            background:Colors.desk;border-width:1px;border-color:root.code<0 ? #e35d65 : field.has-focus ? Colors.accent : Colors.stroke;
            field:=TextInput {
                x:10px;width:parent.width - 20px;height:100%;single-line:true;color:Colors.fg;vertical-alignment:center;
                text:InkColors.hex(root.initial);
                edited=>{if root.code>=0 {
                    root.hue=InkColors.hsv(root.code).h;
                    root.saturation=InkColors.hsv(root.code).s;
                    root.brightness=InkColors.hsv(root.code).v;
                }}
                accepted=>{if root.code>=0 {root.apply(root.code);}}
                key-pressed(e)=>{if e.text==Key.Escape {root.cancel();return accept;}return reject;}
            }
        }
        Text {x:0px;width:100%;y:288px;height:20px;font-size:12px;color:Colors.muted;text:root.code<0 ? "Enter six hex digits, e.g. #2563EB" : "Hex color";}
        HorizontalLayout {x:0px;width:100%;y:320px;height:34px;spacing:8px;alignment:end;
            Action {label:"Cancel";hit=>{root.cancel();}}
            Action {label:"Apply color";primary:true;enabled:root.code>=0;hit=>{root.apply(root.code);}}
        }
    }
    export component Reader inherits Window {
        title: file == "" ? "SNote Reader" : file + "   ·   SNote Reader";
        icon: @image-url("../branding/desktop.png");
        preferred-width: 1120px;
        preferred-height: 790px;
        min-width: 805px;
        min-height: 460px;
        default-font-family: "Segoe UI";
        background: Colors.desk;
        out property <bool> dark: Colors.dark;
        in-out property <int> theme <=> Colors.theme;
        in-out property <int> hue <=> Colors.hue;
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
        in-out property <int> renaming:0;
        in-out property <string> draft;
        callback rename-bookmark(int,string);
        callback delete-bookmark(int);
        in-out property <int> deleting;
        function toggle-sidebar(){if root.library {root.manager=false;root.compact=!root.compact;return;}root.deleting=0;root.expanded=!root.expanded;keys.focus();}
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
        callback style-page(int);
        in-out property<bool> drawing;
        in-out property<bool> can-replace;
        in-out property<bool> pen-available;
        in-out property<string> autosave;
        in-out property<bool> pen-dirty;
        in-out property<int> note-dialog;
        in-out property<bool> note-undo;
        in-out property<bool> note-drive;
        in-out property<string> note-location;
        in-out property<string> note-name;
        in-out property<string> note-input;
        in-out property<string> note-error;

        in-out property<string> pen-error;
        in-out property<int> pen-color: 2450411;
        in-out property<bool> lasso;
        in-out property<bool> photo-selected;
        in-out property<bool> moving-photo;
        in-out property<bool> placing;
        in-out property<int> selected-count;
        in-out property<bool> erasing;
        in-out property<bool> pen-undo;
        in-out property<int> pen-size: 3;
        callback stroke(int,float,float,int);
        callback pen-command(int);
        function finish-pen(){
            root.pen-error="";root.ink-open=false;
            root.pen-command(4);
        }
        in-out property <bool> ink-open;
        in-out property <bool> swap-mode;
        in-out property <int> ink-source;
        in-out property <int> ink-target;
        in-out property <float> ink-width:100;
        in-out property <[InkSwatch]> inks;
        in-out property <[InkSwatch]> targets;
        callback ink-action(int);
        function step(n: int) { root.go(root.page + n); }
        forward-focus: keys;
        keys := FocusScope {
            key-pressed(e) => {
                if root.note-dialog>0 {if e.text==Key.Escape {root.note-dialog=0;} return accept;}
                if root.settings-open {
                    if e.text==Key.Escape {root.settings-open=false;}
                    return accept;
                }
                if root.import-files.length>0 {
                    if e.text==Key.Escape {root.cloud("cancel-import",-1);}
                    return accept;
                }

                if root.drawing && e.text==Key.Escape {root.finish-pen();return accept;}
                if root.drawing && e.modifiers.control && e.text=="z" {root.pen-command(0);return accept;}
                if root.drawing && e.modifiers.control && (e.text=="s" || e.text=="o") {root.finish-pen();return accept;}
                if e.modifiers.control && (e.text == "o" || e.text == "O") { root.choose(); return accept; }
                if e.modifiers.control && (e.text == "b" || e.text == "B") {root.toggle-sidebar();return accept;}
                if root.library || root.total == 0 { return reject; }
                if e.text==Key.Escape { if root.extra || root.ink-open {root.extra=false;root.ink-open=false;} else {root.home();} return accept; }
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
                height:52px;background:Colors.surface;
                HorizontalLayout {
                    padding:9px;spacing:5px;
                    Tool {shape:"left";label:"Back to library";hit=>{root.home();}}
                    Tool {shape:"pane";label:"Bookmarks sidebar";active:root.expanded;hit=>{root.toggle-sidebar();}}
                    Text {text:root.file;overflow:elide;color:Colors.fg;font-size:15px;font-weight:600;horizontal-stretch:1;vertical-alignment:center;}
                    Tool {shape:"left";label:"Previous page";available:root.page>1;hit=>{root.step(-1);}}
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
                    Tool {shape:"right";label:"Next page";available:root.page<root.total;hit=>{root.step(1);}}
                    Divider {}
                    Tool {shape:"minus";label:"Zoom out";available:root.zoom>30;hit=>{root.zoom-by(-10);}}
                    Action {label:root.zoom+"%";hit=>{root.zoom-by(0);}}
                    Tool {shape:"plus";label:"Zoom in";available:root.zoom<400;hit=>{root.zoom-by(10);}}
                    Tool {shape:"fit";label:"Fit width";hit=>{root.zoom-by(0);}}
                    Rectangle {horizontal-stretch:1;}
                    if root.pen-available:Tool {shape:"pen";label:"Edit note";active:root.drawing;hit=>{keys.focus();root.extra=false;root.ink-open=false;if root.drawing {root.finish-pen();} else {root.edit-note();}}}
                    if !root.pdf:Tool {shape:"tune";label:"Ink adjustments";active:root.ink-open;hit=>{keys.focus();root.ink-open=!root.ink-open;root.extra=false;}}
                    Tool {shape:"book";label:root.marked ? "Remove bookmark" : "Save page";active:root.marked;hit=>{root.mark();}}
                    Tool {shape:"more";label:"Reading options";active:root.extra;hit=>{keys.focus();root.extra=!root.extra;root.ink-open=false;}}
                }
            }
            if root.drawing:Rectangle {
                height:48px;background:Colors.surface;
                HorizontalLayout {
                    padding:7px;spacing:5px;alignment:center;
                    Tool {shape:"nib";illustrated:true;paint:InkColors.paint(root.pen-color);label:"Pen";active:!root.lasso&&!root.erasing&&!root.placing&&!root.moving-photo;hit=>{root.pen-command(8);root.erasing=false;}}
                    Tool {shape:"rubber";illustrated:true;label:"Stroke eraser";active:root.erasing;hit=>{root.pen-command(8);root.erasing=true;}}
                    Tool {shape:"loop";illustrated:true;paint:root.lasso ? Colors.accent : Colors.fg;label:"Select enclosed strokes";active:root.lasso;hit=>{root.pen-command(8);root.erasing=false;root.lasso=true;}}
                    Tool {shape:"photo";label:"Insert image";active:root.placing;hit=>{root.pen-command(7);}}
                    Tool {shape:"move-photo";label:"Edit images";active:root.moving-photo;hit=>{root.pen-command(10);}}
                    Divider {}
                    if root.moving-photo && root.photo-selected:Tool {shape:"remove";label:"Delete image";hit=>{root.pen-command(11);}}
                    if root.moving-photo:Text {text:root.photo-selected ? "Drag corners to resize" : "Select an outlined image";color:Colors.fg;vertical-alignment:center;}
                    if root.placing:Text {text:"Tap to place or drag to size";color:Colors.fg;vertical-alignment:center;}
                    if !root.placing && !root.moving-photo:HorizontalLayout {alignment:center;spacing:3px;
                        for c in [1381653,16777215,2450411,15104056,2145154,8415452]:Dot {
                            paint:InkColors.paint(c);active:!root.erasing&&!root.lasso&&root.pen-color==c;
                            pick=>{root.pen-color=c;root.erasing=false;if root.selected-count>0 {root.pen-command(6);}else{root.pen-command(8);}}
                        }
                        Divider {}
                        if !root.lasso:HorizontalLayout {spacing:3px;alignment:center;
                            for size in [2,3,6]:Rectangle {
                                width:30px;height:30px;border-radius:7px;
                                background:root.pen-size==size&&!root.erasing ? Colors.hover : transparent;
                                accessible-role:button;accessible-label:"Pen width "+size;
                                Image {width:26px;height:26px;source:Icons.image-for("sample"+size,((root.pen-color==16777215&&!Colors.dark)||(root.pen-color==1381653&&Colors.dark)) ? Colors.fg : InkColors.paint(root.pen-color),round(26px/1phx));}
                                TouchArea {mouse-cursor:pointer;clicked=>{root.pen-size=size;root.erasing=false;}}
                            }
                        }
                        if root.lasso:Text {text:root.selected-count+" selected";font-size:12px;color:Colors.muted;vertical-alignment:center;}
                        if root.lasso:Tool {shape:"remove";label:"Delete selection";available:root.selected-count>0;hit=>{root.pen-command(5);}}
                    }
                    Divider {}
                    Tool {shape:"reverse";label:"Undo";available:root.pen-undo;hit=>{root.pen-command(0);}}
                    Text {width:76px;text:root.autosave;color:Colors.muted;vertical-alignment:center;horizontal-alignment:center;font-size:12px;}
                    Tool {shape:"finish";label:"Finish editing";active:true;hit=>{root.finish-pen();}}
                }
            }
            HorizontalLayout {
                if root.expanded:Rectangle {
                    width:268px;background:Colors.surface;
                    VerticalLayout {
                        padding:9px;spacing:5px;
                        HorizontalLayout {
                            height:39px;padding-left:9px;
                            Text {text:"Bookmarks";color:Colors.fg;font-size:15px;font-weight:600;vertical-alignment:center;horizontal-stretch:1;}
                            Tool {shape:"plus";label:"Save page";available:!root.marked;hit=>{root.mark();}}
                        }
                        VerticalLayout {
                            spacing:6px;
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
                                    height:root.edit-mark==m.page ? 80px : 42px;border-radius:5px;
                                    background:root.page==m.page ? Colors.hover : jump.has-hover ? Colors.desk : transparent;
                                    Glyph {shape:"book";x:9px;y:12px;tint:root.page==m.page ? Colors.accent : Colors.muted;}
                                    Text {x:36px;y:0px;height:42px;vertical-alignment:center;width:parent.width - 110px;overflow:elide;text:root.deleting==m.page ? "Delete bookmark?" : m.title;color:root.page==m.page ? Colors.accent : Colors.fg;font-size:13px;}
                                    Text {x:parent.width - 76px;y:0px;width:39px;height:42px;vertical-alignment:center;horizontal-alignment:right;text:m.page;color:Colors.muted;font-size:12px;}
                                    jump:=TouchArea {x:0px;y:0px;height:42px;width:parent.width - 36px;mouse-cursor:pointer;clicked=>{root.deleting=0;root.edit-mark=-1;root.go(m.page);keys.focus();}}
                                    Tool {shape:"more";label:"Bookmark options";x:parent.width - 35px;y:4px;hit=>{root.deleting=0;root.edit-mark=root.edit-mark==m.page ? -1 : m.page;}}
                                    if root.edit-mark==m.page:HorizontalLayout {
                                        x:5px;y:40px;width:parent.width - 10px;height:34px;alignment:end;spacing:1px;
                                        Action {label:root.deleting==m.page ? "Cancel" : "Rename";hit=>{
                                            if root.deleting==m.page {root.deleting=0;} else {root.deleting=0;root.edit-mark=-1;root.draft=m.title;root.renaming=m.page;}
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
                        mouse-drag-pan-enabled:!root.drawing;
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
                            if sheet.ready && root.drawing: Image {x:0px;y:0px;width:100%;height:100%;source:sheet.original-ink;image-fit:fill;}
                            if sheet.ready: Image {x:0px;y:0px;width:100%;height:100%;source:sheet.handwriting;image-fit:fill;}
                            if sheet.ready && root.drawing: TouchArea {
                                mouse-cursor:crosshair;
                                pointer-event(e)=>{
                                    if e.button==PointerEventButton.left && e.kind==PointerEventKind.down {root.stroke(sheet.number,self.mouse-x/self.width,self.mouse-y/self.height,0);}
                                    if e.kind==PointerEventKind.up || e.kind==PointerEventKind.cancel {root.stroke(sheet.number,self.mouse-x/self.width,self.mouse-y/self.height,2);}
                                }
                                moved=>{if self.pressed {root.stroke(sheet.number,self.mouse-x/self.width,self.mouse-y/self.height,1);}}
                            }
                            if !sheet.ready: Text { y:24px; height: 30px; text:sheet.label; color:Colors.muted; horizontal-alignment:center; }
                        }
                    }
                }
            }
            if !root.library && root.message != "": Rectangle {
                height:36px; background:Colors.surface;
                Text {x:14px;width:parent.width - 28px;text:root.message; color:Colors.fg; overflow:elide; font-size:13px;}
            }
        }
        in-out property<bool> library:true;
        in-out property<bool> manager:false;
        in-out property<bool> catalog-dirty:true;
        in-out property<int> section:0;
        in-out property<string> find;
        in-out property<bool> alphabetical:false;
        in-out property<bool> rows:false;
        in-out property<bool> compact:false;
        in-out property<bool> extra:false;
        in-out property<int> edit-mark:-1;
        in property<[Card]> cards;
        in property<[DriveRow]> folders;
        private property<int> columns:rows ? 1 : max(1,floor(grid.visible-width / 206px));
        private property<length> slot-width:grid.visible-width / columns;
        private property<length> slot-height:rows ? 78px : min(355px,slot-width * 1.1 + 52px);
        in-out property<length> grid-y <=> grid.viewport-y;
        out property<int> first-card:max(0,floor(-grid-y / slot-height)) * columns;
        out property<int> visible-cards:(ceil(grid.visible-height / slot-height) + 2) * columns;
        function browse(which:int,folder:int){
            if root.busy {return;}root.find="";root.section=which;root.manager=false;root.cloud(folder<0 ? "back" : "open", folder);
        }
        function edit-note(){
            root.pen-error="";
            root.pen-command(root.can-replace ? 1 : 2);
        }
        function home(){if root.drawing {root.pen-command(9);return;}root.drawing=false;root.ink-open=false;root.library=true;root.catalog-dirty=true;root.extra=false;root.manager=false;keys.focus();}
        function settings(){keys.focus();root.location-status="";root.settings-open=true;}
        gallery:=Rectangle {
            visible:root.library; background:Colors.surface;
            x:0px;y:0px;width:100%;height:100%;
            TouchArea {}
            HorizontalLayout {
                spacing:1px;
                Rectangle {
                    width:root.manager ? 310px : root.compact ? 56px : 221px;background:Colors.desk;
                    VerticalLayout {
                        padding:10px;spacing:4px;
                        HorizontalLayout {
                            height:46px;spacing:7px;padding-top:6px;padding-bottom:6px;
                            if !root.compact || root.manager: Rectangle {width:34px;Image {width:26px;height:26px;source:root.icon;}}
                            if !root.compact || root.manager: Text {text:root.manager ? "Google Drive" : "SNote Reader";color:Colors.fg;font-weight:700;font-size:15px;vertical-alignment:center;horizontal-stretch:1;}
                            Tool {shape:root.compact && !root.manager ? "right" : "left";label:"Toggle navigation";hit=>{if root.manager {root.manager=false;}else{root.compact=!root.compact;}}}
                        }
                        if root.manager: VerticalLayout {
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
                                Rectangle {x:9px;y:13px;width:5px;height:27px;border-radius:2px;background:entry.folder ? #e4ac45 : entry.cached ? #289b78 : Colors.accent;}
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
                        if !root.manager && !root.compact: VerticalLayout {
                            spacing:4px;
                            for title[i] in ["All notes","Recent","Bookmarks","Trash"]: Nav {
                                label:title;shape:i==0 ? "note" : i==1 ? "clock" : i==2 ? "book" : "remove";
                                selected:root.section==i && !root.in-folder;hit=>{root.browse(i,-1);}
                            }
                            Rectangle {height:17px;Rectangle {height:1px;background:Colors.stroke;}}
                            HorizontalLayout {
                                height:34px;padding-left:12px;
                                Text {text:"Folders";color:Colors.muted;font-size:13px;font-weight:600;vertical-alignment:center;horizontal-stretch:1;}
                                if root.signed-in: Tool {shape:"plus";label:"New folder";available:!root.busy;hit=>{root.manager=true;root.cloud("folder",-1);}}
                            }
                            if !root.signed-in: Rectangle {height:54px;Text {x:12px;width:parent.width - 24px;font-size:12px;color:Colors.muted;wrap:word-wrap;text:"Connect Google Drive to browse folders.";}}
                            ListView {vertical-stretch:1;
                                for item in root.folders: Nav {label:item.name;shape:"folder";selected:root.in-folder && root.folder-name==item.name;hit=>{root.browse(0,item.index);}}
                            }
                            Rectangle {height:1px;background:Colors.stroke;}
                            Nav {label:"Google Drive";shape:"drive";hit=>{root.manager=true;}}
                            Nav {label:"Settings";shape:"tune";hit=>{root.settings();}}
                        }
                        if root.compact && !root.manager: VerticalLayout {
                            spacing:5px;
                            for name[i] in ["note","clock","book","remove"]:Tool {shape:name;label:i==0 ? "All notes" : i==1 ? "Recent" : i==2 ? "Bookmarks" : "Trash";active:root.section==i && !root.in-folder;hit=>{root.browse(i,-1);}}
                            Rectangle {vertical-stretch:1;}
                            Tool {shape:"drive";label:"Google Drive";hit=>{root.manager=true;}}
                            Tool {shape:"tune";label:"Settings";hit=>{root.settings();}}
                        }
                    }
                }
                VerticalLayout {
                    padding:20px;spacing:12px;
                    HorizontalLayout {
                        height:34px;spacing:8px;
                        Text {text:root.in-folder ? root.folder-name : root.section==1 ? "Recent" : root.section==2 ? "Bookmarks" : root.section==3 ? "Trash" : "All notes";font-size:23px;font-weight:700;overflow:elide;color:Colors.fg;vertical-alignment:center;horizontal-stretch:1;}
                        Entry {width:min(300px,root.width * 0.21);value<=>root.find;hint:"Search notes";}
                        if root.section==3:Action {label:"Find trash folder";hit=>{root.cloud("note-find-trash",-1);}}
                        if root.section!=3:Action {label:"Open file";primary:!root.signed-in;hit=>{root.choose();}}
                        if root.section!=3 && root.signed-in: Action {label:"Import";primary:true;enabled:!root.busy;hit=>{root.cloud("upload",-1);}}
                    }
                    Rectangle {height:1px;background:Colors.stroke;}
                    HorizontalLayout {
                        height:34px;spacing:4px;
                        Action {label:root.alphabetical ? "Name A-Z" : "Last opened";hit=>{root.alphabetical=!root.alphabetical;}}
                        Text {text:root.cards.length==1 ? "1 file" : root.cards.length+" files";font-size:12px;color:Colors.muted;vertical-alignment:center;horizontal-stretch:1;}
                        if root.total>0: Action {label:"Resume reading";hit=>{root.library=false;keys.focus();}}
                        Tool {shape:"grid";label:"Grid view";active:!root.rows;hit=>{root.rows=false;root.grid-y=0px;}}
                        Tool {shape:"list";label:"List view";active:root.rows;hit=>{root.rows=true;root.grid-y=0px;}}
                    }
                    Rectangle {
                        vertical-stretch:1;
                        grid:=ScrollView {
                            viewport-width:self.visible-width;
                            viewport-height:max(self.visible-height,ceil(root.cards.length / root.columns) * root.slot-height);
                            for card[i] in root.cards: Rectangle {
                                x:mod(i,root.columns)*root.slot-width;y:floor(i / root.columns)*root.slot-height;
                                width:root.slot-width - 14px;height:root.slot-height - 12px;
                                visible:i>=root.first-card && i<root.first-card+root.visible-cards;
                                preview:=Rectangle {
                                    x:0px;y:0px;width:root.rows ? 51px : parent.width;height:root.rows ? 64px : parent.height - 52px;
                                    clip:true;background:Colors.desk;border-radius:5px;
                                    if card.ready: Image {source:card.preview;image-fit:cover;vertical-alignment:top;width:100%;height:100%;}
                                    if !card.ready: VerticalLayout {alignment:center;spacing:7px;
                                        HorizontalLayout {alignment:center;Glyph {shape:"note";tint:Colors.muted;}}
                                        Text {text:card.kind;color:Colors.muted;font-size:11px;horizontal-alignment:center;}
                                    }
                                    Rectangle {border-width:1px;border-radius:5px;border-color:open-card.has-hover ? Colors.accent : Colors.stroke;}
                                }
                                Text {x:root.rows ? 67px : 1px;y:root.rows ? 9px : preview.height + 6px;height:21px;width:parent.width - self.x - (card.saved ? 60px : 38px);text:card.title;color:open-card.has-hover ? Colors.accent : Colors.fg;overflow:elide;font-weight:600;font-size:14px;}
                                Text {x:root.rows ? 67px : 1px;y:root.rows ? 32px : preview.height + 27px;height:18px;width:parent.width - self.x - 38px;text:card.detail;color:Colors.muted;overflow:elide;font-size:12px;}
                                if card.saved: Glyph {x:parent.width - 56px;y:root.rows ? 10px : preview.height + 7px;shape:"book";tint:Colors.accent;}
                                Tool {x:parent.width - 34px;y:root.rows ? 13px : preview.height + 5px;shape:"more";label:"Options for "+card.title;available:!root.busy;hit=>{keys.focus();root.cloud("note-menu",i);}}
                                open-card:=TouchArea {x:0px;y:0px;height:100%;width:parent.width - 35px;mouse-cursor:pointer;clicked=>{if card.index==-2 {root.cloud("note-menu",i);}else if card.index<0 {root.cloud("local",i);}else{root.cloud("open",card.index);}}}
                            }
                        }
                        if root.cards.length==0: VerticalLayout {alignment:center;spacing:12px;
                            HorizontalLayout {alignment:center;Image {width:42px;height:42px;source:root.icon;}}
                            Text {text:root.find!="" ? "No matching notes" : root.section==3 ? "Trash is empty" : root.section==2 ? "No bookmarks yet" : root.section==1 ? "No recent notes" : "Open your first note";font-size:20px;font-weight:600;color:Colors.fg;horizontal-alignment:center;}
                            Text {text:root.section==3 ? "Deleted local notes appear here. Use Find trash folder for older deletions." : root.section==2 ? "Save a page in the reader to find its note here." : "Open a local SDOCX or PDF, or browse Google Drive.";font-size:13px;color:Colors.muted;horizontal-alignment:center;wrap:word-wrap;}
                            if root.section!=3:HorizontalLayout {alignment:center;spacing:10px;
                                Action {label:"Open file";primary:true;hit=>{root.choose();}}
                                if !root.signed-in: Action {label:"Connect Google Drive";enabled:!root.busy;hit=>{root.manager=true;root.cloud("connect",-1);}}
                            }
                        }
                    }
                    if root.progress>=0: Rectangle {height:3px;background:Colors.desk;Rectangle {x:0px;width:parent.width * root.progress;background:Colors.accent;}}
                    if root.message!="" || root.cloud-status!="" || root.note-undo: HorizontalLayout {height:34px;
                        Text {text:root.message!="" ? root.message : root.cloud-status;color:Colors.muted;font-size:12px;overflow:elide;vertical-alignment:center;horizontal-stretch:1;}
                        if root.note-undo:Action {label:"Undo delete";enabled:!root.busy;hit=>{root.cloud("note-undo",-1);}}
                        if root.cancellable:Action {label:"Cancel";hit=>{root.cloud("cancel",-1);}}
                    }
                }
            }
        }
        if root.note-dialog>0 && root.library: Rectangle {
            x:0px;y:0px;width:100%;height:100%;background:#0006;
            TouchArea {clicked=>{root.note-dialog=0;}}
            Rectangle {
                width:414px;height:root.note-error!="" ? 268px : 228px;
                background:Colors.surface;border-radius:14px;border-color:Colors.stroke;border-width:1px;
                TouchArea {}
                VerticalLayout {
                    padding:18px;spacing:9px;
                    Text {text:root.note-dialog==5 ? "Permanently delete?" : root.note-dialog==1 || root.note-dialog==4 ? root.note-name : root.note-dialog==2 ? "Rename note" : "Delete "+root.note-name+"?";color:Colors.fg;font-size:18px;font-weight:600;overflow:elide;}
                    Text {text:root.note-location;color:Colors.muted;font-size:12px;overflow:elide;}
                    if root.note-dialog==1:Nav {shape:"pen";label:"Rename";hit=>{root.note-dialog=2;}}
                    if root.note-dialog==4:Nav {shape:"reverse";label:"Restore";hit=>{root.cloud("note-restore",-1);}}
                    if root.note-dialog==4:Nav {shape:"remove";label:"Permanently delete";hit=>{root.note-dialog=5;}}
                    if root.note-dialog==5:Text {text:"Delete "+root.note-name+" and its handwriting from Trash? This cannot be undone.";wrap:word-wrap;color:Colors.fg;}
                    if root.note-dialog==1:Nav {shape:"remove";label:"Delete";hit=>{root.note-dialog=3;}}
                    if root.note-dialog==2:Entry {value<=>root.note-input;hint:"Note name";accepted=>{root.cloud("note-rename",-1);}}
                    if root.note-dialog==3:Text {text:root.note-drive ? "Move this note to Google Drive Trash? It will leave your synced library on all devices." : "Move this file to SNote Trash beside the original? Restore it later from the Trash sidebar.";wrap:word-wrap;color:Colors.fg;}
                    if root.note-error!="":Text {text:root.note-error;color:Colors.fg;wrap:word-wrap;overflow:elide;}
                    HorizontalLayout {height:34px;alignment:end;spacing:8px;
                        Action {label:"Cancel";hit=>{root.note-dialog=0;}}
                        if root.note-dialog==2:Action {label:"Rename";primary:true;enabled:root.note-input!="";hit=>{root.cloud("note-rename",-1);}}
                        if root.note-dialog==5:Action {label:"Delete permanently";primary:true;hit=>{root.cloud("note-purge",-1);}}
                        if root.note-dialog==3:Action {label:"Move to Trash";primary:true;hit=>{root.cloud("note-delete",-1);}}
                    }
                }
            }
        }
        if root.ink-open && !root.library && !root.pdf && root.total>0: ink-panel := Rectangle {
            x:0px;y:0px;width:100%;height:100%;
            property<bool> picking:false;
            TouchArea {clicked=>{keys.focus();root.ink-open=false;}}
            Rectangle {
                x:parent.width - self.width - 56px;y:49px;width:334px;height:root.drawing || parent.picking ? 390px : 410px;
                background:Colors.surface;border-radius:12px;border-width:1px;border-color:Colors.stroke;
                drop-shadow-blur:16px;drop-shadow-offset-y:4px;drop-shadow-color:#00000033;
                TouchArea {}
                if parent.picking:CustomInk {
                    width:298px;height:354px;initial:root.ink-target;
                    cancel=>{keys.focus();ink-panel.picking=false;}
                    apply(c)=>{keys.focus();ink-panel.picking=false;root.ink-action(c);}
                }
                if !parent.picking:Rectangle {
                    width:298px;height:root.drawing ? 354px : 378px;
                    if !root.drawing:Text {x:0px;y:358px;width:100%;height:20px;font-size:12px;color:Colors.muted;horizontal-alignment:center;text:"Preview only. Switch to Edit to save changes.";}
                    Text {x:0px;width:100%;y:0px;height:22px;text:"Ink width";font-weight:600;color:Colors.fg;}
                    Rectangle {x:178px;y:11px - self.height / 2;width:52px;height:root.ink-width * 0.03px;border-radius:4px;background:Colors.fg;}
                    Text {x:0px;width:100%;y:0px;height:22px;text:round(root.ink-width)+"%";color:Colors.fg;horizontal-alignment:right;}
                    Slider {x:0px;width:100%;y:26px;height:28px;minimum:50;maximum:250;step:5;value <=> root.ink-width;changed(v)=>{root.ink-action(-2);}}
                    Rectangle {y:62px;height:1px;background:Colors.stroke;}
                    ChoiceRow {x:0px;width:100%;y:74px;caption:"Color mode";options:["Replace","Swap"];current:root.swap-mode ? 1 : 0;
                        pick(i)=>{root.swap-mode=i==1;root.ink-action(-4);}}
                    Text {x:0px;width:100%;y:149px;height:18px;color:Colors.muted;font-size:12px;font-weight:600;text:"Original color";}
                    if root.inks.length==0:Text {x:0px;width:100%;y:175px;height:24px;text:"No ink colors found";color:Colors.muted;}
                    InkGrid {x:0px;width:100%;y:171px;height:34px;entries:root.inks;selected:root.ink-source;
                        choose(c)=>{root.ink-source=c;root.ink-action(-4);}}
                    if root.inks.length>0:Rectangle {
                        y:211px;height:105px;
                        Text {x:0px;width:100%;y:0px;height:34px;color:Colors.muted;font-size:12px;font-weight:600;text:root.swap-mode ? "Swap with" : "Replace with";}
                        if !root.swap-mode:Action {x:parent.width - self.width;y:0px;label:"Pick any color";selected:true;
                            hit=>{ink-panel.picking=true;}}
                        if !root.swap-mode:Rectangle {x:132px;y:9px;width:16px;height:16px;border-radius:8px;background:InkColors.paint(root.ink-target);border-width:1px;border-color:Colors.stroke;}
                        InkGrid {x:0px;width:100%;y:38px;height:68px;entries:root.targets;selected:root.ink-target;choose(c)=>{root.ink-action(c);}}
                    }
                    Rectangle {y:316px;height:1px;background:Colors.stroke;}
                    Action {x:0px;y:322px;label:"Reset";hit=>{root.ink-action(-1);}}
                    if !root.drawing:Action {x:104px;y:322px;label:"Edit";primary:true;hit=>{root.ink-open=false;root.edit-note();}}
                    Action {x:parent.width - self.width;y:322px;label:"Restore";enabled:root.ink-target!=root.ink-source;hit=>{root.ink-action(-3);}}
                }
            }
        }
        if root.extra && !root.library: Rectangle {
            x:0px;y:0px;width:100%;height:100%;
            TouchArea {clicked=>{root.extra=false;}}
            Rectangle {
                x:parent.width - self.width - 10px;y:49px;
                width:304px;height:root.pdf ? 275px : (root.pen-available && !root.drawing ? 395px : 351px);
                background:Colors.surface;border-radius:12px;border-width:1px;border-color:Colors.stroke;
                drop-shadow-blur:16px;drop-shadow-offset-y:4px;drop-shadow-color:#00000033;
                TouchArea {}
                VerticalLayout {
                    padding:14px;spacing:14px;
                    ChoiceRow {
                        caption:"Page layout";options:["Single page","Continuous"];
                        current:root.continuous ? 1 : 0;
                        pick(i)=>{if (i==1)!=root.continuous {root.toggle();}}
                    }
                    if !root.pdf:ChoiceRow {
                        caption:"Page color";options:["Original","Light","Dark"];
                        current:root.mode;pick(i)=>{if i!=root.mode {root.style-page(i);}}
                    }
                    ChoiceRow {
                        caption:"App theme";options:["System","Light","Dark"];
                        current:root.theme;pick(i)=>{root.theme=i;}
                    }
                    Rectangle {height:1px;background:Colors.stroke;}
                    VerticalLayout {
                        spacing:0px;
                        if root.pen-available && !root.drawing:Nav {shape:"note";label:"Edit a copy";hit=>{root.extra=false;root.pen-error="";root.pen-command(2);}}
                        Nav {shape:"folder";label:"Open file";hit=>{root.extra=false;root.choose();}}
                        Nav {shape:"tune";label:"Settings";hit=>{root.extra=false;root.settings();}}
                    }
                }
            }
        }
        if root.settings-open: Rectangle {
            x:0px;y:0px;width:100%;height:100%;background:#10102088;
            TouchArea {clicked=>{root.settings-open=false;}}
            Rectangle {
                width:510px;height:414px;background:Colors.surface;border-radius:14px;border-color:Colors.stroke;border-width:1px;
                TouchArea {}
                VerticalLayout {
                    padding:22px;spacing:9px;
                    Text {text:"Settings";color:Colors.fg;font-size:21px;font-weight:700;height:30px;}
                    HorizontalLayout {
                        height:36px;spacing:6px;
                        Text {text:"Theme";width:126px;color:Colors.fg;vertical-alignment:center;font-size:14px;}
                        for name[i] in ["System","Light","Dark"]: Action {
                            label:name;selected:root.theme==i;hit=>{root.theme=i;}
                        }
                        Rectangle {horizontal-stretch:1;}
                    }
                    HorizontalLayout {
                        height:36px;spacing:9px;
                        Text {text:"Accent color";width:123px;color:Colors.fg;vertical-alignment:center;font-size:14px;}
                        for swatch[i] in Colors.paints: Dot {
                            paint:swatch;active:root.hue==i;pick=>{root.hue=i;}
                            accessible-role:button;accessible-label:Colors.names[i];
                        }
                        Text {text:Colors.names[root.hue];color:Colors.muted;vertical-alignment:center;font-size:13px;horizontal-stretch:1;}
                    }
                    Rectangle {height:1px;background:Colors.stroke;}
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

// Keep immutable, pre-tinted pixels for every shape, scale and theme. This avoids
// allocating a new GPU colorization target whenever a selection changes.
fn install_icons(ui: &Reader) {
    let colors = ui.global::<InkColors>();
    let paint = |code: i32| {
        let [_, r, g, b] = code.to_be_bytes();
        slint::Color::from_rgb_u8(r,g,b)
    };
    colors.on_paint(paint);
    colors.on_hsv(move |code| {
        let hsv = paint(code).to_hsva();
        InkHSV { h: hsv.hue, s: hsv.saturation, v: hsv.value }
    });
    colors.on_rgb(|h,s,v| (slint::Color::from_hsva(h,s,v,1.).as_argb_encoded() & 0xffffff) as i32);
    colors.on_hex(|code| format!("#{code:06X}").into());
    colors.on_parse(|text| {
        let text = text.trim();
        let digits = text.strip_prefix('#').unwrap_or(text);
        if digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            i32::from_str_radix(digits,16).unwrap_or(-1)
        } else { -1 }
    });
    use slint::{Color, Image, Rgba8Pixel, SharedPixelBuffer};
    use resvg::{tiny_skia,usvg};
    use std::{cell::RefCell,collections::HashMap};

    let cache = RefCell::new(HashMap::new());
    ui.global::<Icons>().on_image_for(move |name, tint: Color, size| {
        let side = size.clamp(1, 144) as u32;
        let svg = match name.as_str() {
            "nib" => include_str!("../icons/nib.svg"),
            "rubber" => include_str!("../icons/rubber.svg"),
            "loop" => include_str!("../icons/loop.svg"),
            "sample2" => include_str!("../icons/sample2.svg"),
            "sample3" => include_str!("../icons/sample3.svg"),
            "sample6" => include_str!("../icons/sample6.svg"),
            "erase" => include_str!("../icons/erase.svg"),
            "lasso" => include_str!("../icons/lasso.svg"),
            "move-photo" => include_str!("../icons/move-photo.svg"),
            "photo" => include_str!("../icons/photo.svg"),
            "reverse" => include_str!("../icons/reverse.svg"),
            "remove" => include_str!("../icons/remove.svg"),
            "finish" => include_str!("../icons/finish.svg"),
            "pen" => include_str!("../icons/pen.svg"),
            "book" => include_str!("../icons/book.svg"),
            "clock" => include_str!("../icons/clock.svg"),
            "fit" => include_str!("../icons/fit.svg"),
            "folder" => include_str!("../icons/folder.svg"),
            "grid" => include_str!("../icons/grid.svg"),
            "left" => include_str!("../icons/left.svg"),
            "list" => include_str!("../icons/list.svg"),
            "minus" => include_str!("../icons/minus.svg"),
            "more" => include_str!("../icons/more.svg"),
            "note" => include_str!("../icons/note.svg"),
            "pane" => include_str!("../icons/pane.svg"),
            "plus" => include_str!("../icons/plus.svg"),
            "right" => include_str!("../icons/right.svg"),
            "tune" => include_str!("../icons/tune.svg"),
            _ => return Image::default(),
        };
        let colored=svg.contains("#abcdef") || name.as_str()=="rubber";
        let key = (name.to_string(), tint.as_argb_encoded(), side);
        cache.borrow_mut().entry(key).or_insert_with(|| {
            let source=svg.replace("#abcdef",&format!("#{:06x}",tint.as_argb_encoded()&0xffffff));
            let tree = usvg::Tree::from_str(&source, &usvg::Options::default()).expect("bundled icon");
            let mut mask = tiny_skia::Pixmap::new(side, side).unwrap();
            let scale = side as f32 / tree.size().width();
            resvg::render(&tree, tiny_skia::Transform::from_scale(scale,scale), &mut mask.as_mut());
            let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(side,side);
            for (pixel, src) in pixels.make_mut_bytes().chunks_exact_mut(4).zip(mask.pixels()) {
                if colored {pixel.copy_from_slice(&[src.red(),src.green(),src.blue(),src.alpha()]);continue;}
                let alpha = src.alpha() as u16 * tint.alpha() as u16 / 255;
                let channel = |v:u8| ((v as u16 * alpha + 127)/255) as u8;
                pixel.copy_from_slice(&[channel(tint.red()),channel(tint.green()),channel(tint.blue()),alpha as u8]);
            }
            Image::from_rgba8_premultiplied(pixels)
        }).clone()
    });
}
