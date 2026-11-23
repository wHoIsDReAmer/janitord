use rayon::prelude::*;

pub(crate) struct Scope<'a, 'scope>(&'a rayon::Scope<'scope>);

impl<'scope> Scope<'_, 'scope> {
    pub(crate) fn spawn<F>(&self, task: F)
    where
        F: FnOnce(&Scope<'_, 'scope>) + Send + 'scope,
    {
        self.0.spawn(move |scope| task(&Scope(scope)));
    }
}

pub(crate) fn scope<'scope, F>(f: F)
where
    F: FnOnce(&Scope<'_, 'scope>) + Send,
{
    rayon::scope(|scope| f(&Scope(scope)));
}

pub(crate) fn map<'a, T, R, F>(items: &'a [T], f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&'a T) -> R + Sync + Send,
{
    items.par_iter().map(f).collect()
}
