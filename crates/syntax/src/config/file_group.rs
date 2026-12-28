//! A group of the source files of a unit, which one of several processes compiles.

/// Group `index` of `count`: the files of a unit dealt by size, each to the group with the
/// fewest bytes so far, the largest first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FileGroup {
    /// The group's number, from 0.
    pub index: u16,
    /// The number of groups, at least 2.
    pub count: u16,
    /// Whether the process types the bodies of the other groups' files too, as what it makes of
    /// its own depends on them.
    pub all_bodies: bool,
}

/// Tells the other processes of a run the names this one's files met and returns those of all;
/// `None` where some process refuses its files.
#[derive(Clone, Copy, Debug)]
pub struct NamesExchange(pub fn(&str) -> Option<String>);

impl PartialEq for NamesExchange {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for NamesExchange {}

impl super::Config {
    /// Makes the run compile the files of `group` only, if there is one, its names agreed with the
    /// other groups' processes by `exchange`.
    pub fn set_file_group(&mut self, group: Option<FileGroup>, exchange: fn(&str) -> Option<String>) {
        self.file_group = group;
        self.names_exchange = group.map(|_| NamesExchange(exchange));
    }
}

impl FileGroup {
    /// Reads `K/N`, a group index below a count of at least 2.
    pub fn parse(text: &str) -> Result<FileGroup, String> {
        let invalid = || format!("{text}: not a file group K/N with K < N and N > 1");
        let (k, n) = text.split_once('/').ok_or_else(invalid)?;
        let (index, count) = (k.parse().map_err(|_| invalid())?, n.parse().map_err(|_| invalid())?);
        match index < count && count > 1 {
            true => Ok(FileGroup { index, count, all_bodies: false }),
            false => Err(invalid()),
        }
    }

    /// Determines the indices of the files whose bodies this group's process leaves out, in
    /// increasing order, of a unit whose files have texts `texts`.
    pub fn left_out<'a>(self, texts: impl ExactSizeIterator<Item = &'a str>) -> Vec<usize> {
        if self.all_bodies {
            return Vec::new();
        }
        let count = texts.len();
        let members = self.members(texts);
        (0..count).filter(|i| members.binary_search(i).is_err()).collect()
    }

    /// Determines the indices of the files in this group, in increasing order, of a unit whose
    /// files have texts `texts`.
    pub fn members<'a>(self, texts: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
        let sizes: Vec<usize> = texts.into_iter().map(str::len).collect();
        let mut order: Vec<usize> = (0..sizes.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(sizes[i]));
        let mut load = vec![0usize; usize::from(self.count)];
        let mut members = Vec::new();
        for i in order {
            let lightest = (0..load.len()).min_by_key(|&g| load[g]).unwrap_or(0);
            load[lightest] += sizes[i];
            if lightest == usize::from(self.index) {
                members.push(i);
            }
        }
        members.sort_unstable();
        members
    }
}

#[cfg(test)]
mod tests {
    use super::FileGroup;

    #[test]
    fn deals_every_file_to_one_group_by_size() {
        let texts = [10, 50, 20, 40, 30].map(|size| "x".repeat(size));
        let groups: Vec<Vec<usize>> = (0..2)
            .map(|index| {
                FileGroup { index, count: 2, all_bodies: false }.members(texts.iter().map(String::as_str))
            })
            .collect();
        assert_eq!(groups, [vec![0, 1, 2], vec![3, 4]]);
    }

    #[test]
    fn refuses_a_group_outside_its_count() {
        assert_eq!(FileGroup::parse("1/4"), Ok(FileGroup { index: 1, count: 4, all_bodies: false }));
        assert!(FileGroup::parse("4/4").is_err());
        assert!(FileGroup::parse("0/1").is_err());
        assert!(FileGroup::parse("x").is_err());
    }
}
