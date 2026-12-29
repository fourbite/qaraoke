//! The second way: QuickJS as a part of the app, through `rquickjs`.

use std::{
    sync::{Arc, Mutex},
    time::Instant,
};

use rquickjs::{
    CatchResultExt, CaughtError, Context, Ctx, Function, Runtime, Value,
    context::intrinsic::{Eval, Json, MapSet, Promise, Proxy, RegExp, RegExpCompiler, TypedArrays},
};

use super::engine::{ANSWER, Clock, Engine, FIRST, Failure, LOAD, LONGEST, MEMORY, STACK};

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
        time: std::time::Duration,
        work: impl for<'js> FnOnce(&Ctx<'js>) -> rquickjs::Result<R>,
    ) -> Result<R, Failure> {
        let end = (self.clock)() + time;
        *self.end.lock().expect("nothing fails with it") = end;
        let result = self.context.with(|ctx| {
            work(&ctx).catch(&ctx).map_err(|error| match error {
                CaughtError::Exception(error) => Failure::thrown(&error.to_string()),
                CaughtError::Value(value) => Failure::Threw(text_of(&value)),
                CaughtError::Error(error) => Failure::Threw(error.to_string()),
            })
        });
        if (self.clock)() >= end {
            return Err(Failure::Late);
        }
        result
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

    fn hear(&mut self, event: &str) -> Result<Option<String>, Failure> {
        let answer = self.within(ANSWER, |ctx| {
            let heard = ctx.json_parse(event)?;
            let hear: Function = ctx.globals().get("hear")?;
            let answer: Value = hear.call((heard,))?;
            if answer.is_undefined() {
                return Ok(None);
            }
            let text = ctx.json_stringify(answer)?;
            text.map(|text| text.to_string()).transpose()
        })?;
        match answer {
            Some(text) if text.len() > LONGEST => {
                Err(Failure::Rubbish("the answer is too long".to_owned()))
            }
            answer => Ok(answer),
        }
    }
}

fn text_of(value: &Value) -> String {
    let text = value.as_string().and_then(|text| text.to_string().ok());
    text.unwrap_or_else(|| format!("{value:?}"))
        .chars()
        .take(200)
        .collect()
}
