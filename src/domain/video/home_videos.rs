use super::home_category_section::HomeCategorySection;
use super::home_video_view::HomeVideoView;
use super::new_for_you_video_view::NewForYouVideoView;

/// The videos of the home sections, in section order. A YouTube video
/// appears in at most one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeVideos {
    pub new_for_you: Vec<NewForYouVideoView>,
    pub continue_watching: Vec<HomeVideoView>,
    pub categories: Vec<HomeCategorySection>,
    pub quick_watches: Vec<HomeVideoView>,
    pub latest: Vec<HomeVideoView>,
}
