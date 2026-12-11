use assistant_protocol::assistant::{self, BlockKind, LineKind};
use bern::prelude::*;

#[bern::session]
pub struct Draft {
    pub endpoint: String,
    pub model: String,
    pub key: String,
    pub prompt: String,
}

#[component]
pub fn app(app: assistant::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle:AppWindows, primary:main){
            Window(id:main,title:tr!{"en"=>"Agent Console","zh-Hans"=>"Agent Console"},initial:open,width:880,height:660,min_width:540,min_height:420){
                Column(gap:0,align:leading){
                    Row(gap:12,padding_x:24,padding_y:12,align:center){
                        Text(content:tr!{"en"=>"✳","zh-Hans"=>"✳"},style:title2,color:status.warning)
                        Text(content:tr!{"en"=>"Agent Console","zh-Hans"=>"Agent Console"},style:code,bold:true,font_size:16)
                        Spacer
                        Text(content:app.model,style:code,emphasis:secondary)
                        IconButton(id:new_chat,label:tr!{"en"=>"New chat","zh-Hans"=>"新对话"},icon:"plus",enabled:!app.busy) => app.new_chat()
                        PopoverButton(id:settings,label:tr!{"en"=>"API settings","zh-Hans"=>"API 设置"},icon:"gearshape",placement:below){
                            Column(gap:10,padding:18,width:340,align:leading){
                                Text(content:tr!{"en"=>"API settings","zh-Hans"=>"API 设置"},style:headline)
                                TextInput(id:endpoint,label:tr!{"en"=>"API URL","zh-Hans"=>"API 地址"},value:draft.endpoint,prompt:app.endpoint)
                                TextInput(id:model,label:tr!{"en"=>"Model","zh-Hans"=>"模型"},value:draft.model,prompt:app.model)
                                TextInput(id:key,label:tr!{"en"=>"API key","zh-Hans"=>"API 密钥"},value:draft.key,kind:secure,clear_key:app.saved)
                                if app.has_key {
                                    Button(id:clear,label:tr!{"en"=>"Clear saved key","zh-Hans"=>"清除已保存密钥"},prominence:plain,enabled:!app.busy) => app.clear_key()
                                }
                                Row(gap:8){
                                    Button(id:test,label:tr!{"en"=>"Test connection","zh-Hans"=>"测试连接"},enabled:!app.busy) => app.test(draft.endpoint,draft.model,draft.key)
                                    Button(id:save,label:tr!{"en"=>"Save","zh-Hans"=>"保存"},prominence:prominent,enabled:!app.busy) => app.save(draft.endpoint,draft.model,draft.key)
                                }
                                if app.notice != "" {Text(content:app.notice,style:caption,emphasis:secondary)}
                            }
                        }
                    }
                    Divider
                    ScrollView(scroll_to:app.last_id,scroll_key:app.scroll_tick,anchor:1){
                        Column(gap:15,padding_x:24,padding_y:20,align:leading){
                            if app.empty {
                                Column(gap:12,align:leading){
                                    Text(content:tr!{"en"=>"Try a task","zh-Hans"=>"试试这些任务"},style:headline)
                                    Button(id:sample_search,label:tr!{"en"=>"Find science fiction titles in the sample catalog","zh-Hans"=>"在示例片库中找两部科幻作品"},prominence:plain) => draft.prompt.set("在示例片库中找两部科幻作品，比较它们的发行年份。")
                                    Button(id:sample_scan,label:tr!{"en"=>"Scan the sample folder for duplicate and missing episodes","zh-Hans"=>"扫描样例文件夹，找出重复和缺失的集数"},prominence:plain) => draft.prompt.set("启动样例文件扫描，分批读取结果，找出重集和缺集。")
                                    Button(id:sample_note,label:tr!{"en"=>"Save a note for later","zh-Hans"=>"写一条待办备忘"},prominence:plain) => draft.prompt.set("添加一条备忘：补查第 3 集。然后列出我的备忘。")
                                }
                            }
                            ForEach(items:app.lines,key:id) |line| {
                                match line.kind {
                                    LineKind::User => {
                                        Row(align:top,gap:10){
                                            Text(content:tr!{"en"=>"❯","zh-Hans"=>"❯"},style:code,color:status.warning,bold:true)
                                            Text(content:line.text,style:code,selectable:true)
                                        }
                                    }
                                    LineKind::Reasoning => {
                                        Disclosure(id:reasoning,label:tr!{"en"=>"Thinking","zh-Hans"=>"思考过程"},open:line.expanded){
                                            message_blocks(blocks:line.blocks)
                                        } => app.set_reasoning_open(line.id,line.expanded)
                                    }
                                    LineKind::Assistant => {
                                        Row(align:top,gap:10){
                                            Text(content:tr!{"en"=>"●","zh-Hans"=>"●"},style:caption)
                                            message_blocks(blocks:line.blocks)
                                        }
                                    }
                                    LineKind::Source => {
                                        Row(align:top,gap:8) {
                                            Text(content:tr!{"en"=>"Source","zh-Hans"=>"来源"},style:caption,emphasis:secondary)
                                            Text(content:line.text,markdown:true,selectable:true)
                                        }
                                    }
                                    LineKind::Tool => {
                                        Column(gap:3,align:leading){
                                            Text(content:tr!{"en"=>"⏺ {name}","zh-Hans"=>"⏺ {name}";name:line.title},style:code,color:status.success)
                                            Text(content:line.text,style:code,emphasis:secondary,selectable:true)
                                        }
                                    }
                                    LineKind::Error => {
                                        Column(gap:3,align:leading){
                                            Text(content:line.title,style:code,color:status.error)
                                            Text(content:line.text,selectable:true)
                                        }
                                    }
                                    _ => {
                                        Column(gap:3,align:leading){
                                            Text(content:line.title,style:code,emphasis:secondary)
                                            if line.text != "" {Text(content:line.text,style:code,selectable:true)}
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if app.approval {
                        Column(gap:6,padding_x:24,padding_y:10,align:leading){
                            Text(content:app.approval_text,style:code,selectable:true)
                            Row(gap:8){
                                Button(id:allow,label:tr!{"en"=>"Allow once","zh-Hans"=>"允许这一次"},prominence:prominent) => app.approve(true)
                                Button(id:deny,label:tr!{"en"=>"Decline","zh-Hans"=>"拒绝"}) => app.approve(false)
                            }
                        }
                    }
                    Divider
                    Column(gap:8,padding_x:24,padding_y:14,align:leading){
                        Row(gap:10,align:center){
                            Text(content:tr!{"en"=>"❯","zh-Hans"=>"❯"},style:code,color:status.warning,bold:true,font_size:18)
                            TextInput(id:prompt,label:tr!{"en"=>"Message","zh-Hans"=>"消息"},label_hidden:true,value:draft.prompt,clear_key:app.sent,prompt:tr!{"en"=>"Ask the assistant…","zh-Hans"=>"给助手发消息…"}) => app.ask(draft.prompt)
                            if app.busy {
                                Button(id:cancel,label:tr!{"en"=>"Stop","zh-Hans"=>"停止"}) => app.cancel()
                            } else {
                                Button(id:send,label:tr!{"en"=>"Send","zh-Hans"=>"发送"},enabled:draft.prompt != "",prominence:prominent) => app.ask(draft.prompt)
                            }
                        }
                        if app.notice != "" {Text(content:app.notice,style:caption,emphasis:secondary)}
                        else {
                            if app.empty {
                                Text(content:tr!{"en"=>"Connect a model in API settings. Return to send.","zh-Hans"=>"在 API 设置中连接模型，按回车发送。"},style:caption,emphasis:secondary)
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn message_blocks(blocks: Vec<assistant::MarkdownBlock>) -> impl View {
    ui! {
        Column(gap:7,align:leading) {
            ForEach(items:blocks,key:id) |block| {
                Row(gap:6,align:top) {
                    if block.marker != "" { Text(content:block.marker,emphasis:secondary) }
                    match block.kind {
                        BlockKind::Title => { Text(content:block.text,markdown:true,style:title,bold:true,selectable:true) }
                        BlockKind::Heading => { Text(content:block.text,markdown:true,style:title2,bold:true,selectable:true) }
                        BlockKind::Subheading => { Text(content:block.text,markdown:true,style:headline,selectable:true) }
                        BlockKind::Code => { Text(content:block.text,style:code,selectable:true) }
                        BlockKind::Rule => { Column { Divider } }
                        BlockKind::Table => {
                            ScrollView(axis:horizontal) {
                                Column(gap:5,align:leading) {
                                    ForEach(items:block.rows,key:id) |row| {
                                        Row(gap:8,align:top) {
                                            ForEach(items:row.cells,key:id) |cell| {
                                                Column(width:cell.width,align:leading) {
                                                    Text(content:cell.text,markdown:true,bold:row.header,selectable:true)
                                                }
                                            }
                                        }
                                        if row.header { Divider }
                                    }
                                }
                            }
                        }
                        _ => { Text(content:block.text,markdown:true,selectable:true) }
                    }
                }
            }
        }
    }
}
