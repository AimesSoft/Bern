use assistant_protocol::assistant::{self, BlockKind, LineKind, ProviderKind};
use bern::prelude::*;

#[bern::session]
pub struct Draft {
    pub provider: ProviderKind,
    pub endpoint: String,
    pub model: String,
    pub cli_command: String,
    pub key: String,
    pub settings_open: bool,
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
                        if app.model != "" {
                            Text(content:app.model,style:code,emphasis:secondary)
                        } else {
                            match app.provider {
                                ProviderKind::Api => {}
                                ProviderKind::Agy => { Text(content:tr!{"en"=>"agy","zh-Hans"=>"agy"},style:code,emphasis:secondary) }
                                ProviderKind::Claude => { Text(content:tr!{"en"=>"claude","zh-Hans"=>"claude"},style:code,emphasis:secondary) }
                                ProviderKind::Codex => { Text(content:tr!{"en"=>"codex","zh-Hans"=>"codex"},style:code,emphasis:secondary) }
                                ProviderKind::CustomCli => { Text(content:tr!{"en"=>"CLI","zh-Hans"=>"CLI"},style:code,emphasis:secondary) }
                            }
                        }
                        IconButton(id:new_chat,label:tr!{"en"=>"New chat","zh-Hans"=>"新对话"},icon:"plus",enabled:!app.busy) => app.new_chat()
                        PopoverButton(id:settings,label:tr!{"en"=>"Assistant settings","zh-Hans"=>"助手设置"},icon:"gearshape",placement:below,presented:draft.settings_open){
                            Column(gap:10,padding:18,width:340,align:leading){
                                Watch(value:app.profile_rev) => draft.provider.set(app.provider)
                                Watch(value:app.profile_rev) => draft.endpoint.set(app.endpoint)
                                Watch(value:app.profile_rev) => draft.model.set(app.model)
                                Watch(value:app.profile_rev) => draft.cli_command.set(app.cli_command)
                                Watch(value:draft.settings_open) => draft.provider.set(app.provider)
                                Watch(value:draft.settings_open) => draft.endpoint.set(app.endpoint)
                                Watch(value:draft.settings_open) => draft.model.set(app.model)
                                Watch(value:draft.settings_open) => draft.cli_command.set(app.cli_command)
                                Text(content:tr!{"en"=>"Assistant settings","zh-Hans"=>"助手设置"},style:headline)
                                if app.cli_supported {
                                    Picker(id:provider,label:tr!{"en"=>"Backend","zh-Hans"=>"方式"},value:draft.provider,style:menu)
                                }
                                if draft.provider == ProviderKind::Api {
                                    TextInput(id:endpoint,label:tr!{"en"=>"API URL","zh-Hans"=>"API 地址"},value:draft.endpoint,prompt:tr!{"en"=>"https://api.openai.com/v1","zh-Hans"=>"https://api.openai.com/v1"})
                                    TextInput(id:model,label:tr!{"en"=>"Model","zh-Hans"=>"模型"},value:draft.model,prompt:tr!{"en"=>"gpt-4o-mini","zh-Hans"=>"gpt-4o-mini"})
                                    if app.has_key {
                                        TextInput(id:key_saved,label:tr!{"en"=>"API key","zh-Hans"=>"API 密钥"},value:draft.key,prompt:tr!{"en"=>"Saved (leave blank to keep)","zh-Hans"=>"已保存，留空保持不变"},kind:secure,clear_key:app.saved)
                                        Button(id:clear,label:tr!{"en"=>"Clear saved key","zh-Hans"=>"清除已保存密钥"},prominence:plain,enabled:!app.busy) => app.clear_key()
                                    } else {
                                        TextInput(id:key,label:tr!{"en"=>"API key","zh-Hans"=>"API 密钥"},value:draft.key,prompt:tr!{"en"=>"sk-...","zh-Hans"=>"sk-..."},kind:secure,clear_key:app.saved)
                                    }
                                } else {
                                    match draft.provider {
                                        ProviderKind::Agy => {
                                            if app.detected_agy != "" {
                                                TextInput(id:agy_path,label:tr!{"en"=>"CLI path","zh-Hans"=>"CLI 路径"},value:draft.cli_command,prompt:app.detected_agy)
                                            } else {
                                                TextInput(id:agy_path_missing,label:tr!{"en"=>"CLI path","zh-Hans"=>"CLI 路径"},value:draft.cli_command,prompt:tr!{"en"=>"Auto-detect (not found)","zh-Hans"=>"自动检测（未找到）"})
                                            }
                                        }
                                        ProviderKind::Claude => {
                                            if app.detected_claude != "" {
                                                TextInput(id:claude_path,label:tr!{"en"=>"CLI path","zh-Hans"=>"CLI 路径"},value:draft.cli_command,prompt:app.detected_claude)
                                            } else {
                                                TextInput(id:claude_path_missing,label:tr!{"en"=>"CLI path","zh-Hans"=>"CLI 路径"},value:draft.cli_command,prompt:tr!{"en"=>"Auto-detect (not found)","zh-Hans"=>"自动检测（未找到）"})
                                            }
                                        }
                                        ProviderKind::Codex => {
                                            if app.detected_codex != "" {
                                                TextInput(id:codex_path,label:tr!{"en"=>"CLI path","zh-Hans"=>"CLI 路径"},value:draft.cli_command,prompt:app.detected_codex)
                                            } else {
                                                TextInput(id:codex_path_missing,label:tr!{"en"=>"CLI path","zh-Hans"=>"CLI 路径"},value:draft.cli_command,prompt:tr!{"en"=>"Auto-detect (not found)","zh-Hans"=>"自动检测（未找到）"})
                                            }
                                        }
                                        ProviderKind::CustomCli => {
                                            TextInput(id:custom_cli,label:tr!{"en"=>"CLI command","zh-Hans"=>"CLI 命令"},value:draft.cli_command,prompt:tr!{"en"=>"e.g. my-agent --prompt {{prompt}}","zh-Hans"=>"例如：my-agent --prompt {{prompt}}"})
                                        }
                                        ProviderKind::Api => {}
                                    }
                                    TextInput(id:cli_model,label:tr!{"en"=>"Model","zh-Hans"=>"模型"},value:draft.model,prompt:tr!{"en"=>"Default model","zh-Hans"=>"默认模型"})
                                }
                                Row(gap:8){
                                    Button(id:test,label:tr!{"en"=>"Test connection","zh-Hans"=>"测试连接"},enabled:!app.busy) => app.test(draft.provider,draft.endpoint,draft.model,draft.cli_command,draft.key)
                                    Button(id:save,label:tr!{"en"=>"Save","zh-Hans"=>"保存"},prominence:prominent,enabled:!app.busy) => app.save(draft.provider,draft.endpoint,draft.model,draft.cli_command,draft.key)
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
                                Text(content:tr!{"en"=>"Connect a model or local CLI in Assistant settings. Return to send.","zh-Hans"=>"在助手设置中配置模型或本地 CLI，按回车发送。"},style:caption,emphasis:secondary)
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
