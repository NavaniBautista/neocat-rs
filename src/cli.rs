use crate::{
    agent::{Event, Job, Running},
    config::Config,
    store::{Project, clean},
};
use anyhow::{Result, bail};
use crossterm::{
    event::{
        self, DisableBracketedPaste, EnableBracketedPaste, KeyCode, KeyEventKind, KeyModifiers,
    },
    execute, terminal,
};
use std::{
    io::{self, IsTerminal},
    time::Duration,
};

struct Raw;
impl Drop for Raw {
    fn drop(&mut self) {
        let _ = execute!(io::stderr(), DisableBracketedPaste);
        let _ = terminal::disable_raw_mode();
    }
}
async fn permission(p: &Project, title: &str, detail: &str) -> Result<bool> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        eprintln!(
            "Hace falta tu autorización en una terminal interactiva. {}",
            clean(title)
        );
        return Ok(false);
    }
    execute!(io::stderr(), EnableBracketedPaste)?;
    let _guard = Raw;
    eprintln!(
        "\n/\\_/\\   {}\n\n{}\n\nCtrl+Y autoriza una vez · N o Esc rechaza",
        clean(title),
        clean(detail)
    );
    terminal::enable_raw_mode()?;
    loop {
        if p.take_stop() {
            return Ok(false);
        }
        if event::poll(Duration::from_millis(5))?
            && let event::Event::Key(k) = event::read()?
            && k.kind == KeyEventKind::Press
        {
            match k.code {
                KeyCode::Char('y') if k.modifiers == KeyModifiers::CONTROL => return Ok(true),
                KeyCode::Esc | KeyCode::Char('n' | 'N') => return Ok(false),
                KeyCode::Char('c') if k.modifiers == KeyModifiers::CONTROL => return Ok(false),
                _ => {}
            }
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
}
pub async fn run(job: Job, c: &Config, p: &Project) -> Result<String> {
    let _lock = p.lock()?;
    let mut journal = p.journal()?;
    let mut config = c.clone();
    journal.preferences(&mut config);
    let mut task = Running::start(job, &config, p, &journal);
    let mut interval = tokio::time::interval(Duration::from_millis(180));
    loop {
        tokio::select! {
            event=task.events.recv()=>{
                let Some(e)=event else{bail!("Se perdió la conexión con el proceso de Neo.")};
                task.record(&e,p,&mut journal)?;
                match e{
                    Event::Approval(req)=>{
                        let yes=permission(p,&req.title,&req.detail).await?;
                        let _=req.reply.send(yes);
                    }
                    Event::Activity(line)=>eprintln!("· {}",clean(&line)),
                    Event::State(m,_) if io::stderr().is_terminal()=>eprintln!("  =^..^=  {}",m.name()),
                    Event::Done(result)=>return result,
                    _=>{}
                }
            }
            _=interval.tick()=>if p.take_stop(){bail!("Turno interrumpido.")},
            _=tokio::signal::ctrl_c()=>bail!("Turno interrumpido."),
        }
    }
}
pub async fn events(p: &Project, json: bool) -> Result<()> {
    use std::io::Write;
    let mut last = String::new();
    let mut tick = tokio::time::interval(Duration::from_millis(160));
    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c()=>return Ok(()),
            _ = tick.tick()=>{
                let s=p.status()?;
                let line=if json {serde_json::to_string(&s)?}else{
                    format!("{} · {}  {}",s.proyecto,s.estado,s.detalle)
                };
                if line!=last{
                    if let Err(e)=writeln!(io::stdout().lock(),"{}",clean(&line)){
                        if e.kind()==io::ErrorKind::BrokenPipe {return Ok(());}
                        return Err(e.into())
                    }
                    last=line;
                }
            }
        }
    }
}
pub async fn odd(p: &Project, c: &Config, line: &str) -> Result<String> {
    use crate::odd::{ResultView, handle};
    let read_only = matches!(
        line.split_whitespace().next(),
        None | Some("ayuda" | "ultimo" | "exportar" | "engram")
    );
    let _lease = if read_only { None } else { Some(p.lock()?) };
    let mut j = p.journal()?;
    match handle(&mut j, line)? {
        ResultView::Show(view) => Ok(view),
        ResultView::Save(view) => {
            p.persist(&j)?;
            Ok(view)
        }
        ResultView::Job(job) => run(job, c, p).await,
    }
}
