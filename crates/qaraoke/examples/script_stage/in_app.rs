//! The second way: QuickJS as a part of the app, through `rquickjs`.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use rquickjs::{
    CatchResultExt, CaughtError, Context, Ctx, Function, Runtime, Value,
    context::intrinsic::{Eval, Json, MapSet, Promise, Proxy, RegExp, RegExpCompiler, TypedArrays},
};

use super::engine::{Clock, Engine, FIRST, Failure, LOAD, LONGEST, MEMORY, STACK};

pub struct InApp {
    context: Context,
    clock: Clock,
    end: Arc<Mutex<Instant>>,
}

impl InApp {
    pub fn new(clock: Clock) -> Result<Self, Failure> {
        let runtime = Runtime::new().map_err(|_| Failure::Broken)?;
        runtime.set_memory_limit(MEMORY);
        runtime.set_max_stack_size(STACK);
        let end = Arc::new(Mutex::new(clock() + LOAD));
        let (now, until) = (clock.clone(), end.clone());
        // Only what asks here can be stopped. Some loops inside of QuickJS never do.
        let is_late = move || now() >= *until.lock().expect("nothing fails with it");
        runtime.set_interrupt_handler(Some(Box::new(is_late)));
        // Everything but `Date`, `performance`, `WeakRef` and what a browser adds. The same list is in `glue.c`.
        type Parts = (
            Eval,
            RegExpCompiler,
            RegExp,
            Json,
            Proxy,
            MapSet,
            TypedArrays,
            Promise,
        );
        let context = Context::custom::<Parts>(&runtime).map_err(|_| Failure::Broken)?;
        Ok(Self {
            context,
            clock,
            end,
        })
    }

    fn within<R>(
        &self,
        time: Duration,
        work: impl for<'js> FnOnce(&Ctx<'js>) -> rquickjs::Result<R>,
    ) -> Result<R, Failure> {
        let end = (self.clock)() + time;
        *self.end.lock().expect("nothing fails with it") = end;
        let result = self.context.with(|ctx| {
            work(&ctx).catch(&ctx).map_err(|error| match error {
                CaughtError::Exception(error) => {
                    let name: String = error.get("name").unwrap_or_default();
                    let message = error.message().unwrap_or_default();
                    Failure::thrown(&format!("{name}: {message}"))
                }
                CaughtError::Value(value) => Failure::Threw(text_of(&value)),
                CaughtError::Error(error) => Failure::Threw(error.to_string()),
            })
        });
        let is_late = (self.clock)() >= end;
        match result {
            // A full memory makes everything slow, so it says more than that the answer is late.
            Err(Failure::TooMuchMemory) => result,
            _ if is_late => Err(Failure::Late),
            _ => result,
        }
    }
}

impl Engine for InApp {
    fn load(&mut self, script: &str) -> Result<(), Failure> {
        self.within(LOAD, |ctx| {
            let mut options = rquickjs::context::EvalOptions::default();
            options.strict = false;
            ctx.eval::<(), _>(FIRST)?;
            ctx.eval_with_options::<Value, _>(script, options)
                .map(|_| ())
        })
    }

    fn hear(&mut self, event: &str, time: Duration) -> Result<Option<serde_json::Value>, Failure> {
        let answer = self.within(time, |ctx| {
            let heard = ctx.json_parse(event)?;
            let hear: Function = ctx.globals().get("hear")?;
            let answer: Value = hear.call((heard,))?;
            if answer.is_undefined() {
                return Ok(None);
            }
            let text = ctx.json_stringify(answer)?;
            text.map(|text| text.to_string()).transpose()
        })?;
        let Some(answer) = answer else {
            return Ok(None);
        };
        if answer.len() > LONGEST {
            return Err(Failure::Rubbish("the answer is too long".to_owned()));
        }
        let answer = serde_json::from_str(&answer);
        answer
            .map(Some)
            .map_err(|_| Failure::Rubbish("the answer cannot be read".to_owned()))
    }
}

fn text_of(value: &Value) -> String {
    let text = value.as_string().and_then(|text| text.to_string().ok());
    text.unwrap_or_else(|| format!("{value:?}"))
        .chars()
        .take(200)
        .collect()
}
