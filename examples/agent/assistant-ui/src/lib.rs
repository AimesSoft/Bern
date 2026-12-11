use assistant_protocol::assistant;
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
        WindowSet(handle: AppWindows,primary:main){
            Window(id:main,title:tr!{"en"=>"Assistant","zh-Hans"=>"应用助手"},initial:open,width:560,height:520){
                Form{
                    TextInput(id:endpoint,label:tr!{"en"=>"API base URL","zh-Hans"=>"API 地址"},value:draft.endpoint,prompt:app.endpoint)
                    TextInput(id:model,label:tr!{"en"=>"Model","zh-Hans"=>"模型"},value:draft.model,prompt:app.model)
                    TextInput(id:key,label:tr!{"en"=>"API key","zh-Hans"=>"API 密钥"},kind:secure,value:draft.key)
                    if app.has_key { Button(id:clear,label:tr!{"en"=>"Clear saved key","zh-Hans"=>"清除已保存密钥"}) => app.clear_key() }
                    Button(id:test,label:tr!{"en"=>"Test connection","zh-Hans"=>"测试连接"}) => app.test(draft.endpoint,draft.model,draft.key)
                    Button(id:save,label:tr!{"en"=>"Save settings","zh-Hans"=>"保存设置"}) => app.save(draft.endpoint,draft.model,draft.key)
                    TextInput(id:prompt,label:tr!{"en"=>"Message","zh-Hans"=>"消息"},value:draft.prompt) => app.ask(draft.prompt)
                    Button(id:send,label:tr!{"en"=>"Send","zh-Hans"=>"发送"}) => app.ask(draft.prompt)
                    if app.busy { Button(id:cancel,label:tr!{"en"=>"Cancel","zh-Hans"=>"取消"}) => app.cancel() }
                    Text(content:app.reply)
                }
            }
        }
    }
}
